//! HTTP handlers for the launcher API.

use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
    Extension, Json,
};
use crm_core::{require_property_access, CurrentUser};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    adaptive::feedback::FeedbackProcessor,
    capabilities::{check_action_permission, default_permissions_for_role},
    commands::{filter_commands, get_commands, get_quick_actions, LauncherCommand},
    create_search_registry,
    error::LauncherError,
    grammar::{parse_query, ParsedQuery},
    intent::{analyze_query_full, Intent, NavigationDestination},
    search::{apply_ranking, ActionContext, EntityType, RankingWeights, SearchResult, UserRole},
    signals::{load_property_signals, load_user_signals, record_access, record_selection},
    LauncherState,
};

// =============================================================================
// Request/Response Types
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct SearchParams {
    pub q: String,
    pub property_id: String,
    #[serde(default)]
    pub user_id: Option<Uuid>,
    #[serde(default)]
    pub user_role: Option<String>,
    #[serde(default = "default_limit")]
    pub limit: i32,
    /// Use Tantivy for fast full-text search (if indexed)
    #[serde(default)]
    pub fast: bool,
}

fn default_limit() -> i32 {
    10
}

#[derive(Debug, Serialize)]
pub struct SearchResponse {
    pub results: Vec<SearchResult>,
    pub commands: Vec<LauncherCommand>,
    pub meta: SearchMeta,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action_context: Option<ActionContext>,
}

#[derive(Debug, Serialize)]
pub struct SearchMeta {
    pub query: String,
    pub duration_ms: u64,
    pub total: usize,
    pub personalized: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detected_intent: Option<DetectedIntent>,
}

#[derive(Debug, Serialize)]
pub struct DetectedIntent {
    #[serde(rename = "type")]
    pub intent_type: String,
    pub confidence: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filters: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_hint: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub extracted_entities: Vec<ExtractedEntityInfo>,
}

#[derive(Debug, Serialize)]
pub struct ExtractedEntityInfo {
    #[serde(rename = "type")]
    pub entity_type: String,
    pub reference: String,
    pub confidence: f32,
}

#[derive(Debug, Deserialize)]
pub struct SuggestionsParams {
    pub property_id: String,
    #[serde(default)]
    pub user_id: Option<Uuid>,
    #[serde(default)]
    pub user_role: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SuggestionsResponse {
    pub recent: Vec<SearchResult>,
    pub suggested: Vec<SearchResult>,
    pub quick_actions: Vec<LauncherCommand>,
}

#[derive(Debug, Deserialize)]
pub struct SelectRequest {
    pub query: String,
    pub selected_id: String,
    pub selected_type: String,
    pub property_id: String,
    pub user_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct AccessRequest {
    pub entity_type: String,
    pub entity_id: String,
    pub access_type: String,
    pub property_id: String,
    pub user_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct ParamSuggestParams {
    pub param_type: String,
    pub query: String,
    pub property_id: String,
    #[serde(default = "default_param_limit")]
    pub limit: i32,
}

fn default_param_limit() -> i32 {
    8
}

#[derive(Debug, Deserialize)]
pub struct CommandExecutionRequest {
    pub command_id: String,
    pub property_id: String,
    pub user_id: Uuid,
    #[serde(default)]
    pub params: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
pub struct ParamSuggestion {
    pub value: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub score: f64,
}

impl From<SearchResult> for ParamSuggestion {
    fn from(result: SearchResult) -> Self {
        Self {
            value: result.id,
            label: result.title,
            subtitle: result.subtitle,
            icon: Some(result.icon.to_string()),
            score: result.score,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ParamSuggestResponse {
    pub suggestions: Vec<ParamSuggestion>,
}

// =============================================================================
// Handlers
// =============================================================================

/// Search across all entity types.
pub async fn search(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Query(params): Query<SearchParams>,
) -> Result<impl IntoResponse, LauncherError> {
    require_property_access(&state.pool, &user, &params.property_id).await?;

    let start = std::time::Instant::now();
    let query = params.q.trim();

    if query.is_empty() {
        return Err(LauncherError::InvalidQuery("Query cannot be empty".into()));
    }

    // Run full intent detection with entity extraction
    let analysis = analyze_query_full(query);
    let intent_match = &analysis.intent_match;
    let detected_intent = build_detected_intent(&analysis);

    // Handle high-confidence intents directly
    if intent_match.confidence >= 0.85 {
        match &intent_match.intent {
            Intent::Help => {
                let user_permissions = get_user_permissions(&params.user_role);
                return Ok(Json(SearchResponse {
                    results: vec![],
                    commands: get_commands(&user_permissions),
                    meta: SearchMeta {
                        query: query.to_string(),
                        duration_ms: start.elapsed().as_millis() as u64,
                        total: 0,
                        personalized: false,
                        detected_intent,
                    },
                    action_context: None,
                }));
            }
            Intent::Navigate(nav) => {
                let href = match &nav.destination {
                    NavigationDestination::Dashboard => "/dashboard",
                    NavigationDestination::Settings => "/settings",
                    NavigationDestination::Units => "/units",
                    NavigationDestination::Residents => "/residents",
                    NavigationDestination::Parking => "/parking",
                    NavigationDestination::Leasing => "/leasing",
                    NavigationDestination::Team => "/settings/team",
                    NavigationDestination::Reports => "/reports",
                    NavigationDestination::Custom(path) => path.as_str(),
                };

                let nav_result = SearchResult {
                    id: format!("nav:{}", href),
                    entity_type: EntityType::Setting,
                    title: format!("Go to {}", format_destination(&nav.destination)),
                    subtitle: Some(href.to_string()),
                    icon: "arrow-right",
                    href: href.to_string(),
                    score: 1.0,
                    match_reason: Some("intent".to_string()),
                    deep_paths: vec![],
                    context_hint: None,
                };

                return Ok(Json(SearchResponse {
                    results: vec![nav_result],
                    commands: vec![],
                    meta: SearchMeta {
                        query: query.to_string(),
                        duration_ms: start.elapsed().as_millis() as u64,
                        total: 1,
                        personalized: false,
                        detected_intent,
                    },
                    action_context: None,
                }));
            }
            Intent::Create(create) => {
                let user_permissions = get_user_permissions(&params.user_role);
                let create_commands: Vec<_> = get_commands(&user_permissions)
                    .into_iter()
                    .filter(|c| {
                        c.id.starts_with("new-")
                            && matches_entity_type(&c.id, create.entity_type)
                    })
                    .collect();

                return Ok(Json(SearchResponse {
                    results: vec![],
                    commands: create_commands,
                    meta: SearchMeta {
                        query: query.to_string(),
                        duration_ms: start.elapsed().as_millis() as u64,
                        total: 0,
                        personalized: false,
                        detected_intent,
                    },
                    action_context: None,
                }));
            }
            Intent::Search(search_intent) => {
                // Use intent to guide search - will be handled below with enhanced filtering
                let search_query = if intent_match.remaining_query.is_empty() {
                    // If no remaining query, search broadly for the entity type
                    ""
                } else {
                    intent_match.remaining_query.as_str()
                };

                return execute_intent_search(
                    &state,
                    &params,
                    query,
                    search_query,
                    search_intent,
                    detected_intent,
                    start,
                )
                .await;
            }
            _ => {}
        }
    }

    // Fall back to grammar parsing for unrecognized or low-confidence queries
    let parsed = parse_query(query);

    match parsed {
        ParsedQuery::Command { ref name } => {
            let user_permissions = get_user_permissions(&params.user_role);
            let all_commands = get_commands(&user_permissions);
            let filtered = if name.is_empty() {
                all_commands
            } else {
                filter_commands(&all_commands, name)
            };

            return Ok(Json(SearchResponse {
                results: vec![],
                commands: filtered,
                meta: SearchMeta {
                    query: query.to_string(),
                    duration_ms: start.elapsed().as_millis() as u64,
                    total: 0,
                    personalized: false,
                    detected_intent: None,
                },
                action_context: None,
            }));
        }

        ParsedQuery::EntityAction {
            ref entity,
            ref action,
            ref payload,
        } => {
            let registry = create_search_registry();
            let mut results = registry
                .search_all(&state.pool, &params.property_id, entity, 5)
                .await;

            let personalized = apply_ranking_if_user(&state.pool, &params, &mut results).await;
            results.truncate(5);

            // Capability gate: only return action_context if user has permission
            let action_context = if let Some(target) = results.first() {
                let role_perms = get_action_permissions(&params.user_role);
                if check_action_permission(action, target.entity_type, &role_perms).is_some() {
                    Some(ActionContext {
                        action: action.clone(),
                        payload: payload.clone(),
                        target_entity: Some(target.id.clone()),
                    })
                } else {
                    // Permission denied: silently drop the action context
                    // User never learns this action exists
                    None
                }
            } else {
                None
            };

            let total = results.len();

            return Ok(Json(SearchResponse {
                results,
                commands: vec![],
                meta: SearchMeta {
                    query: query.to_string(),
                    duration_ms: start.elapsed().as_millis() as u64,
                    total,
                    personalized,
                    detected_intent: None,
                },
                action_context,
            }));
        }

        ParsedQuery::ContextualAction {
            ref action,
            ref payload,
        } => {
            // Contextual actions require page context from frontend to determine
            // the target entity type. For now, we return no action_context and
            // let the frontend handle it with its local knowledge.
            // TODO: Accept optional `context_entity_type` param from frontend
            let _ = (action, payload); // Silence unused warnings

            return Ok(Json(SearchResponse {
                results: vec![],
                commands: vec![],
                meta: SearchMeta {
                    query: query.to_string(),
                    duration_ms: start.elapsed().as_millis() as u64,
                    total: 0,
                    personalized: false,
                    detected_intent: None,
                },
                action_context: None,
            }));
        }

        ParsedQuery::Entity { ref identifier } | ParsedQuery::Search { text: ref identifier } => {
            // Try Tantivy fast path if requested and index exists
            let mut results = if params.fast && state.tantivy.engine().has_index(&params.property_id) {
                state.tantivy
                    .search(&params.property_id, identifier, params.limit as usize)
                    .unwrap_or_else(|e| {
                        tracing::warn!(error = %e, "Tantivy search failed, falling back to SQL");
                        vec![]
                    })
            } else {
                vec![]
            };

            // Fall back to SQL providers if Tantivy returned no results or wasn't used
            if results.is_empty() {
                let registry = create_search_registry();
                results = registry
                    .search_all(&state.pool, &params.property_id, identifier, params.limit)
                    .await;
            }

            let personalized = apply_ranking_if_user(&state.pool, &params, &mut results).await;
            results.truncate(params.limit as usize);

            let user_permissions = get_user_permissions(&params.user_role);
            let commands = filter_commands(&get_commands(&user_permissions), identifier);

            let total = results.len();

            return Ok(Json(SearchResponse {
                results,
                commands,
                meta: SearchMeta {
                    query: query.to_string(),
                    duration_ms: start.elapsed().as_millis() as u64,
                    total,
                    personalized,
                    detected_intent: None,
                },
                action_context: None,
            }));
        }
    }
}

async fn apply_ranking_if_user(
    pool: &PgPool,
    params: &SearchParams,
    results: &mut Vec<SearchResult>,
) -> bool {
    if let Some(user_id) = params.user_id {
        let user_signals = load_user_signals(pool, user_id, &params.property_id)
            .await
            .unwrap_or_default();
        let property_signals = load_property_signals(pool, &params.property_id)
            .await
            .unwrap_or_default();
        let role = params
            .user_role
            .as_deref()
            .map(UserRole::from_str)
            .unwrap_or(UserRole::PropertyAdmin);

        apply_ranking(
            results,
            &user_signals,
            &property_signals,
            role,
            RankingWeights::default(),
        );
        true
    } else {
        results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        false
    }
}

/// Get zero-state suggestions (recent items, suggested items).
pub async fn suggestions(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Query(params): Query<SuggestionsParams>,
) -> Result<impl IntoResponse, LauncherError> {
    // Verify user has access to this property
    require_property_access(&state.pool, &user, &params.property_id).await?;

    let suggested = Vec::new();

    // Load recent items - batched to avoid N+1 queries
    let recent = if let Some(user_id) = params.user_id {
        let recent_items =
            crate::signals::get_recent_items(&state.pool, user_id, &params.property_id, 5).await?;
        resolve_entities_batch(&state.pool, &params.property_id, recent_items).await
    } else {
        vec![]
    };

    let user_permissions = get_user_permissions(&params.user_role);
    let quick_actions = get_quick_actions(&user_permissions);

    Ok(Json(SuggestionsResponse {
        recent,
        suggested,
        quick_actions,
    }))
}

/// Record a selection from search results (for learning).
pub async fn select(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Json(req): Json<SelectRequest>,
) -> Result<impl IntoResponse, LauncherError> {
    // Verify user has access to this property
    require_property_access(&state.pool, &user, &req.property_id).await?;

    // Record to Postgres for frecency scoring
    record_selection(
        &state.pool,
        req.user_id,
        &req.property_id,
        &req.query,
        &req.selected_id,
        &req.selected_type,
    )
    .await?;

    // Also record as an access
    record_access(
        &state.pool,
        req.user_id,
        &req.property_id,
        &req.selected_type,
        &req.selected_id,
        "search_click",
    )
    .await?;

    // Emit Redis signals for adaptive learning (async, fire-and-forget)
    let processor = FeedbackProcessor::new(state.cache.clone());
    let user_id_str = req.user_id.to_string();

    // Boost the selected type in user's type bias
    processor
        .on_selection(&user_id_str, &req.selected_type, &[])
        .await;

    // Bump trending score for this entity in the property
    let entity_key = format!("{}:{}", req.selected_type, req.selected_id);
    processor.bump_trending(&req.property_id, &entity_key).await;

    Ok((StatusCode::OK, Json(serde_json::json!({"status": "ok"}))))
}

/// Record an entity access (page view, edit, etc).
pub async fn access(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Json(req): Json<AccessRequest>,
) -> Result<impl IntoResponse, LauncherError> {
    // Verify user has access to this property
    require_property_access(&state.pool, &user, &req.property_id).await?;

    // Record to Postgres
    record_access(
        &state.pool,
        req.user_id,
        &req.property_id,
        &req.entity_type,
        &req.entity_id,
        &req.access_type,
    )
    .await?;

    // Emit Redis signals for adaptive learning
    let processor = FeedbackProcessor::new(state.cache.clone());
    let user_id_str = req.user_id.to_string();

    // Boost the accessed type in user's type bias
    processor
        .on_selection(&user_id_str, &req.entity_type, &[])
        .await;

    // Bump trending score for this entity
    let entity_key = format!("{}:{}", req.entity_type, req.entity_id);
    processor.bump_trending(&req.property_id, &entity_key).await;

    Ok((StatusCode::OK, Json(serde_json::json!({"status": "ok"}))))
}

/// POST /api/launcher/cleanup - Clean up old launcher data.
/// Admin-only endpoint to prune historical search and access data.
pub async fn cleanup(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
) -> Result<impl IntoResponse, LauncherError> {
    // Only super admins can run cleanup
    if user.role != "super_admin" {
        return Err(LauncherError::Forbidden);
    }

    // Retain 90 days of data
    let retention_days = 90;
    let (searches_deleted, accesses_deleted) =
        crate::signals::cleanup_old_data(&state.pool, retention_days).await
            .map_err(LauncherError::Database)?;

    tracing::info!(
        "Launcher cleanup: deleted {} searches, {} accesses (retention: {} days)",
        searches_deleted, accesses_deleted, retention_days
    );

    Ok((StatusCode::OK, Json(serde_json::json!({
        "status": "ok",
        "searches_deleted": searches_deleted,
        "accesses_deleted": accesses_deleted,
        "retention_days": retention_days
    }))))
}

/// POST /api/launcher/command-executed - Record command execution for learning.
/// Tracks which commands users run to improve suggestions.
pub async fn command_executed(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Json(req): Json<CommandExecutionRequest>,
) -> Result<impl IntoResponse, LauncherError> {
    // Verify user has access to this property
    require_property_access(&state.pool, &user, &req.property_id).await?;

    // Record to Postgres as a command access
    record_access(
        &state.pool,
        req.user_id,
        &req.property_id,
        "command",
        &req.command_id,
        "execution",
    )
    .await?;

    // Emit Redis signals for adaptive learning
    let processor = FeedbackProcessor::new(state.cache.clone());
    let user_id_str = req.user_id.to_string();

    // Boost command type in user's type bias
    processor
        .on_selection(&user_id_str, "command", &[])
        .await;

    // Bump trending score for this command
    let entity_key = format!("command:{}", req.command_id);
    processor.bump_trending(&req.property_id, &entity_key).await;

    tracing::debug!(
        command_id = %req.command_id,
        user_id = %req.user_id,
        property_id = %req.property_id,
        "Command execution recorded"
    );

    Ok((StatusCode::OK, Json(serde_json::json!({"status": "ok"}))))
}

/// GET /api/launcher/suggest-params - Suggest values for command parameters.
/// Used for autocomplete when entering parameterized commands.
pub async fn suggest_params(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Query(params): Query<ParamSuggestParams>,
) -> Result<impl IntoResponse, LauncherError> {
    require_property_access(&state.pool, &user, &params.property_id).await?;

    let query = params.query.trim();
    let limit = params.limit.min(20);

    // Map param_type to EntityType for unified search
    let entity_type = match params.param_type.to_lowercase().as_str() {
        "unit" => Some(EntityType::Unit),
        "person" | "resident" => Some(EntityType::Person),
        "vehicle" => Some(EntityType::Vehicle),
        "pass" => Some(EntityType::Pass),
        "prospect" => None, // Prospects not yet in EntityType
        _ => return Ok(Json(ParamSuggestResponse { suggestions: vec![] })),
    };

    let suggestions = if let Some(target_type) = entity_type {
        // Use unified SearchProviders for known entity types
        let registry = create_search_registry();
        let results = registry
            .search_all(&state.pool, &params.property_id, query, limit)
            .await;

        // Filter to requested type and convert to ParamSuggestion
        results
            .into_iter()
            .filter(|r| r.entity_type == target_type)
            .map(ParamSuggestion::from)
            .collect()
    } else {
        // Fall back to custom query for prospects (not yet in SearchProviders)
        suggest_prospects(&state.pool, &params.property_id, query, limit).await
    };

    Ok(Json(ParamSuggestResponse { suggestions }))
}

async fn suggest_prospects(pool: &PgPool, property_id: &str, query: &str, limit: i32) -> Vec<ParamSuggestion> {
    sqlx::query_as::<_, (String, String, String, Option<String>, String)>(
        r#"
        SELECT pr.id, pr.first_name, pr.last_name, pr.email, pr.status::text
        FROM prospects pr
        WHERE pr.property_id = $1
          AND (LOWER(pr.first_name) LIKE $2
               OR LOWER(pr.last_name) LIKE $2
               OR LOWER(pr.first_name || ' ' || pr.last_name) LIKE $2
               OR LOWER(COALESCE(pr.email, '')) LIKE $2)
        ORDER BY
            CASE WHEN LOWER(pr.first_name) LIKE $3 OR LOWER(pr.last_name) LIKE $3 THEN 0 ELSE 1 END,
            pr.created_at DESC
        LIMIT $4
        "#,
    )
    .bind(property_id)
    .bind(format!("%{}%", query))
    .bind(format!("{}%", query))
    .bind(limit)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .enumerate()
    .map(|(i, row)| ParamSuggestion {
        value: row.0,
        label: format!("{} {}", row.1, row.2),
        subtitle: row.3.or_else(|| Some(row.4.clone())),
        icon: Some("user-plus".to_string()),
        score: 1.0 - (i as f64 * 0.1),
    })
    .collect()
}

// =============================================================================
// Helpers
// =============================================================================

/// Get permissions from user role for command filtering.
fn get_user_permissions(role: &Option<String>) -> Vec<String> {
    let role_str = role.as_deref().unwrap_or("property_admin");
    match role_str.to_lowercase().as_str() {
        "super_admin" | "superadmin" => vec![
            "parking:guest_pass:create".to_string(),
            "parking:vehicle:create".to_string(),
            "parking:pass:create".to_string(),
            "parking:vehicle:read".to_string(),
            "people:resident:create".to_string(),
            "people:prospect:create".to_string(),
            "units:read".to_string(),
        ],
        "property_admin" => vec![
            "parking:guest_pass:create".to_string(),
            "parking:vehicle:create".to_string(),
            "parking:pass:create".to_string(),
            "parking:vehicle:read".to_string(),
            "people:resident:create".to_string(),
            "units:read".to_string(),
        ],
        "enforcement" => vec![
            "parking:vehicle:read".to_string(),
            "parking:guest_pass:create".to_string(),
        ],
        "leasing" => vec![
            "people:resident:create".to_string(),
            "people:prospect:create".to_string(),
            "units:read".to_string(),
        ],
        _ => vec!["units:read".to_string()],
    }
}

/// Get action permissions from user role for grammar capability gating.
fn get_action_permissions(role: &Option<String>) -> Vec<String> {
    let role_str = role.as_deref().unwrap_or("property_admin");
    default_permissions_for_role(role_str)
}

/// Resolve multiple entities in batch, grouped by type.
/// This eliminates N+1 queries by fetching all entities of each type in one query.
async fn resolve_entities_batch(
    pool: &PgPool,
    property_id: &str,
    items: Vec<(String, String)>,
) -> Vec<SearchResult> {
    use std::collections::HashMap;

    if items.is_empty() {
        return vec![];
    }

    // Group entity IDs by type
    let mut by_type: HashMap<String, Vec<String>> = HashMap::new();
    let mut order: Vec<(String, String)> = Vec::with_capacity(items.len());

    for (id, entity_type) in items {
        by_type.entry(entity_type.clone()).or_default().push(id.clone());
        order.push((id, entity_type));
    }

    // Fetch all entities by type in parallel
    let (units, persons, vehicles, passes) = tokio::join!(
        resolve_units_batch(pool, property_id, by_type.get("unit").cloned().unwrap_or_default()),
        resolve_persons_batch(pool, property_id, by_type.get("person").cloned().unwrap_or_default()),
        resolve_vehicles_batch(pool, by_type.get("vehicle").cloned().unwrap_or_default()),
        resolve_passes_batch(pool, property_id, by_type.get("pass").cloned().unwrap_or_default()),
    );

    // Build lookup map
    let mut results_map: HashMap<String, SearchResult> = HashMap::new();
    for r in units { results_map.insert(r.id.clone(), r); }
    for r in persons { results_map.insert(r.id.clone(), r); }
    for r in vehicles { results_map.insert(r.id.clone(), r); }
    for r in passes { results_map.insert(r.id.clone(), r); }

    // Return in original order
    order.into_iter()
        .filter_map(|(id, _)| results_map.remove(&id))
        .collect()
}

async fn resolve_units_batch(pool: &PgPool, property_id: &str, ids: Vec<String>) -> Vec<SearchResult> {
    if ids.is_empty() { return vec![]; }

    sqlx::query_as::<_, (String, String, Option<String>, Option<i64>)>(
        r#"
        SELECT u.id, u.label, p.name,
            (SELECT COUNT(*) FROM residents r WHERE r.unit_id = u.id AND r.status = 'current')
        FROM units u
        JOIN properties p ON u.property_id = p.id
        WHERE u.id = ANY($1) AND u.property_id = $2
        "#,
    )
    .bind(&ids)
    .bind(property_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|row| SearchResult {
        id: row.0.clone(),
        entity_type: EntityType::Unit,
        title: format!("Unit {}", row.1),
        subtitle: row.2,
        icon: "home",
        href: format!("/units/{}", row.0),
        score: 0.0,
        match_reason: Some("recent".to_string()),
        deep_paths: crate::search::get_deep_paths(EntityType::Unit),
        context_hint: None,
    })
    .collect()
}

async fn resolve_persons_batch(pool: &PgPool, property_id: &str, ids: Vec<String>) -> Vec<SearchResult> {
    if ids.is_empty() { return vec![]; }

    sqlx::query_as::<_, (String, String, String, Option<String>)>(
        r#"
        SELECT p.id, p.first_name, p.last_name, u.label
        FROM persons p
        LEFT JOIN residents r ON r.person_id = p.id AND r.status = 'current'
        LEFT JOIN units u ON r.unit_id = u.id
        WHERE p.id = ANY($1) AND p.property_id = $2
        "#,
    )
    .bind(&ids)
    .bind(property_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|row| SearchResult {
        id: row.0.clone(),
        entity_type: EntityType::Person,
        title: format!("{} {}", row.1, row.2),
        subtitle: row.3.map(|u| format!("Unit {}", u)),
        icon: "user",
        href: format!("/people/{}", row.0),
        score: 0.0,
        match_reason: Some("recent".to_string()),
        deep_paths: crate::search::get_deep_paths(EntityType::Person),
        context_hint: None,
    })
    .collect()
}

async fn resolve_vehicles_batch(pool: &PgPool, ids: Vec<String>) -> Vec<SearchResult> {
    if ids.is_empty() { return vec![]; }

    sqlx::query_as::<_, (String, String, Option<String>, Option<String>)>(
        r#"
        SELECT v.id, v.plate, v.make, v.model
        FROM parking_vehicles v
        WHERE v.id = ANY($1)
        "#,
    )
    .bind(&ids)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|row| {
        let subtitle = match (row.2, row.3) {
            (Some(make), Some(model)) => Some(format!("{} {}", make, model)),
            (Some(make), None) => Some(make),
            _ => None,
        };
        SearchResult {
            id: row.0.clone(),
            entity_type: EntityType::Vehicle,
            title: row.1.to_uppercase(),
            subtitle,
            icon: "car",
            href: format!("/parking/vehicles/{}", row.0),
            score: 0.0,
            match_reason: Some("recent".to_string()),
            deep_paths: crate::search::get_deep_paths(EntityType::Vehicle),
            context_hint: None,
        }
    })
    .collect()
}

async fn resolve_passes_batch(pool: &PgPool, property_id: &str, ids: Vec<String>) -> Vec<SearchResult> {
    if ids.is_empty() { return vec![]; }

    sqlx::query_as::<_, (String, String, String, Option<String>)>(
        r#"
        SELECT pp.id, pp.pass_code, pp.category::text, u.label
        FROM parking_passes pp
        LEFT JOIN units u ON pp.unit_id = u.id
        WHERE pp.id = ANY($1) AND pp.property_id = $2
        "#,
    )
    .bind(&ids)
    .bind(property_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .map(|row| SearchResult {
        id: row.0.clone(),
        entity_type: EntityType::Pass,
        title: format!("Pass {}", row.1),
        subtitle: row.3.map(|u| format!("{} - Unit {}", row.2, u)),
        icon: "ticket",
        href: format!("/parking/passes/{}", row.0),
        score: 0.0,
        match_reason: Some("recent".to_string()),
        deep_paths: crate::search::get_deep_paths(EntityType::Pass),
        context_hint: None,
    })
    .collect()
}

// =============================================================================
// Tantivy Index Management
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct ReindexParams {
    pub property_id: String,
}

#[derive(Debug, Serialize)]
pub struct ReindexResponse {
    pub status: String,
    pub documents_indexed: usize,
    pub duration_ms: u64,
}

/// POST /api/launcher/reindex - Rebuild Tantivy index for a property.
/// This populates the in-memory search index from the database.
pub async fn reindex(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Json(params): Json<ReindexParams>,
) -> Result<impl IntoResponse, LauncherError> {
    // Only admins can trigger reindex
    if !matches!(user.role.as_str(), "super_admin" | "property_admin") {
        return Err(LauncherError::Forbidden);
    }

    require_property_access(&state.pool, &user, &params.property_id).await?;

    let start = std::time::Instant::now();

    let count = state.tantivy
        .index_property(&state.pool, &params.property_id)
        .await?;

    let duration_ms = start.elapsed().as_millis() as u64;

    tracing::info!(
        property_id = %params.property_id,
        documents = count,
        duration_ms = duration_ms,
        "Tantivy index rebuilt"
    );

    Ok(Json(ReindexResponse {
        status: "ok".to_string(),
        documents_indexed: count,
        duration_ms,
    }))
}

/// GET /api/launcher/index-status - Check Tantivy index status for a property.
pub async fn index_status(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Query(params): Query<ReindexParams>,
) -> Result<impl IntoResponse, LauncherError> {
    require_property_access(&state.pool, &user, &params.property_id).await?;

    let has_index = state.tantivy.engine().has_index(&params.property_id);
    let doc_count = if has_index {
        state.tantivy.engine().document_count(&params.property_id).unwrap_or(0)
    } else {
        0
    };

    Ok(Json(serde_json::json!({
        "property_id": params.property_id,
        "indexed": has_index,
        "document_count": doc_count
    })))
}

#[derive(Debug, Deserialize)]
pub struct SyncEntityParams {
    pub property_id: String,
    pub entity_type: String,
    pub entity_id: String,
}

/// POST /api/launcher/sync-entity - Sync a single entity to the Tantivy index.
/// Call this after creating/updating/deleting an entity to keep the index fresh.
pub async fn sync_entity(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Json(params): Json<SyncEntityParams>,
) -> Result<impl IntoResponse, LauncherError> {
    require_property_access(&state.pool, &user, &params.property_id).await?;

    // Only sync if the property has an index
    if !state.tantivy.engine().has_index(&params.property_id) {
        return Ok(Json(serde_json::json!({
            "status": "skipped",
            "reason": "property not indexed"
        })));
    }

    match params.entity_type.as_str() {
        "unit" => {
            state.tantivy
                .sync_unit(&state.pool, &params.property_id, &params.entity_id)
                .await?;
        }
        "person" => {
            state.tantivy
                .sync_person(&state.pool, &params.property_id, &params.entity_id)
                .await?;
        }
        _ => {
            // Unknown entity type - skip silently
            return Ok(Json(serde_json::json!({
                "status": "skipped",
                "reason": "unsupported entity type"
            })));
        }
    }

    Ok(Json(serde_json::json!({
        "status": "ok",
        "entity_type": params.entity_type,
        "entity_id": params.entity_id
    })))
}

// =============================================================================
// Intent Detection Helpers
// =============================================================================

use crate::intent::{FullAnalysis, SearchIntent, SearchFilter};

fn build_detected_intent(analysis: &FullAnalysis) -> Option<DetectedIntent> {
    let intent_match = &analysis.intent_match;

    let (intent_type, entity_type, filters, entity_hint) = match &intent_match.intent {
        Intent::Search(s) => {
            let filters: Vec<String> = s
                .filters
                .iter()
                .map(|f| match f {
                    SearchFilter::Status { value } => format!("status:{}", value),
                    SearchFilter::Type { value } => format!("type:{}", value),
                    SearchFilter::Recent => "recent".to_string(),
                    SearchFilter::Overdue => "overdue".to_string(),
                })
                .collect();
            (
                "search",
                s.entity_type.map(|t| t.as_str().to_string()),
                if filters.is_empty() { None } else { Some(filters) },
                s.entity_hint.clone(),
            )
        }
        Intent::Create(c) => ("create", Some(c.entity_type.as_str().to_string()), None, None),
        Intent::Navigate(_) => ("navigate", None, None, None),
        Intent::Action(a) => ("action", Some(a.action.clone()), None, a.target_hint.clone()),
        Intent::Help => ("help", None, None, None),
        Intent::Unknown => return None,
    };

    let extracted_entities: Vec<ExtractedEntityInfo> = analysis
        .extracted_entities
        .iter()
        .map(|e| ExtractedEntityInfo {
            entity_type: e.entity_type.as_str().to_string(),
            reference: e.reference.clone(),
            confidence: e.confidence,
        })
        .collect();

    Some(DetectedIntent {
        intent_type: intent_type.to_string(),
        confidence: intent_match.confidence,
        entity_type,
        filters,
        entity_hint,
        extracted_entities,
    })
}

fn format_destination(dest: &NavigationDestination) -> String {
    match dest {
        NavigationDestination::Dashboard => "Dashboard".to_string(),
        NavigationDestination::Settings => "Settings".to_string(),
        NavigationDestination::Units => "Units".to_string(),
        NavigationDestination::Residents => "Residents".to_string(),
        NavigationDestination::Parking => "Parking".to_string(),
        NavigationDestination::Leasing => "Leasing".to_string(),
        NavigationDestination::Team => "Team".to_string(),
        NavigationDestination::Reports => "Reports".to_string(),
        NavigationDestination::Custom(s) => s.clone(),
    }
}

fn matches_entity_type(command_id: &str, entity_type: EntityType) -> bool {
    match entity_type {
        EntityType::Pass => command_id.contains("pass"),
        EntityType::GuestPass => command_id.contains("guest"),
        EntityType::Vehicle => command_id.contains("vehicle"),
        EntityType::Person => command_id.contains("resident") || command_id.contains("person"),
        EntityType::Unit => command_id.contains("unit"),
        EntityType::Lease => command_id.contains("lease"),
        _ => false,
    }
}

async fn execute_intent_search(
    state: &LauncherState,
    params: &SearchParams,
    original_query: &str,
    search_query: &str,
    search_intent: &SearchIntent,
    detected_intent: Option<DetectedIntent>,
    start: std::time::Instant,
) -> Result<Json<SearchResponse>, LauncherError> {
    let registry = create_search_registry();

    // Determine what to search for:
    // 1. If we have an entity_hint (e.g., "204" from "unit 204"), use that
    // 2. Otherwise use the remaining search_query
    let effective_query = search_intent
        .entity_hint
        .as_deref()
        .unwrap_or(search_query);

    // If we have an entity type hint, search that type specifically
    let mut results = if let Some(entity_type) = search_intent.entity_type {
        // Search with type filter
        let all_results = if effective_query.is_empty() {
            // No remaining query - get recent/popular of this type
            registry
                .search_all(&state.pool, &params.property_id, "", params.limit)
                .await
        } else {
            registry
                .search_all(&state.pool, &params.property_id, effective_query, params.limit)
                .await
        };

        // Filter to the intended type
        all_results
            .into_iter()
            .filter(|r| r.entity_type == entity_type)
            .collect::<Vec<_>>()
    } else {
        // No type hint - search everything
        if effective_query.is_empty() {
            vec![]
        } else {
            registry
                .search_all(&state.pool, &params.property_id, effective_query, params.limit)
                .await
        }
    };

    // Apply status filters if present
    for filter in &search_intent.filters {
        match filter {
            SearchFilter::Status { value } => {
                // Filter results by status (context_hint or match_reason might indicate status)
                // This is a hint - actual filtering would need DB support
                tracing::debug!(status = %value, "Intent filter: status");
            }
            SearchFilter::Recent => {
                // Boost recent items - already handled by ranking
            }
            SearchFilter::Overdue => {
                // Would need to filter by overdue status
                tracing::debug!("Intent filter: overdue");
            }
            _ => {}
        }
    }

    let personalized = apply_ranking_if_user(&state.pool, params, &mut results).await;
    results.truncate(params.limit as usize);

    // Get matching commands
    let user_permissions = get_user_permissions(&params.user_role);
    let commands = if search_query.is_empty() {
        get_commands(&user_permissions)
            .into_iter()
            .filter(|c| {
                if let Some(et) = search_intent.entity_type {
                    matches_entity_type(&c.id, et)
                } else {
                    true
                }
            })
            .collect()
    } else {
        filter_commands(&get_commands(&user_permissions), search_query)
    };

    let total = results.len();

    Ok(Json(SearchResponse {
        results,
        commands,
        meta: SearchMeta {
            query: original_query.to_string(),
            duration_ms: start.elapsed().as_millis() as u64,
            total,
            personalized,
            detected_intent,
        },
        action_context: None,
    }))
}

