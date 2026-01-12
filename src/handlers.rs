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
                },
                action_context: None,
            }));
        }

        ParsedQuery::Entity { ref identifier } | ParsedQuery::Search { text: ref identifier } => {
            let registry = create_search_registry();
            let mut results = registry
                .search_all(&state.pool, &params.property_id, identifier, params.limit)
                .await;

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

    let query = params.query.trim().to_lowercase();
    let limit = params.limit.min(20);

    let suggestions = match params.param_type.to_lowercase().as_str() {
        "unit" => suggest_units(&state.pool, &params.property_id, &query, limit).await,
        "person" | "resident" => suggest_persons(&state.pool, &params.property_id, &query, limit).await,
        "vehicle" => suggest_vehicles(&state.pool, &params.property_id, &query, limit).await,
        "pass" => suggest_passes(&state.pool, &params.property_id, &query, limit).await,
        "prospect" => suggest_prospects(&state.pool, &params.property_id, &query, limit).await,
        _ => vec![],
    };

    Ok(Json(ParamSuggestResponse { suggestions }))
}

async fn suggest_units(pool: &PgPool, property_id: &str, query: &str, limit: i32) -> Vec<ParamSuggestion> {
    sqlx::query_as::<_, (String, String, Option<i64>)>(
        r#"
        SELECT u.id, u.label,
            (SELECT COUNT(*) FROM residents r WHERE r.unit_id = u.id AND r.status = 'current')
        FROM units u
        WHERE u.property_id = $1
          AND (LOWER(u.label) LIKE $2 OR LOWER(u.label) LIKE $3)
        ORDER BY
            CASE WHEN LOWER(u.label) = $4 THEN 0
                 WHEN LOWER(u.label) LIKE $3 THEN 1
                 ELSE 2 END,
            u.label
        LIMIT $5
        "#,
    )
    .bind(property_id)
    .bind(format!("%{}%", query))
    .bind(format!("{}%", query))
    .bind(query)
    .bind(limit)
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .enumerate()
    .map(|(i, row)| ParamSuggestion {
        value: row.0,
        label: format!("Unit {}", row.1),
        subtitle: row.2.map(|c| if c == 1 { "1 resident".to_string() } else { format!("{} residents", c) }),
        icon: Some("home".to_string()),
        score: 1.0 - (i as f64 * 0.1),
    })
    .collect()
}

async fn suggest_persons(pool: &PgPool, property_id: &str, query: &str, limit: i32) -> Vec<ParamSuggestion> {
    sqlx::query_as::<_, (String, String, String, Option<String>)>(
        r#"
        SELECT p.id, p.first_name, p.last_name, u.label
        FROM persons p
        LEFT JOIN residents r ON r.person_id = p.id AND r.status = 'current'
        LEFT JOIN units u ON r.unit_id = u.id
        WHERE p.property_id = $1
          AND (LOWER(p.first_name) LIKE $2
               OR LOWER(p.last_name) LIKE $2
               OR LOWER(p.first_name || ' ' || p.last_name) LIKE $2)
        ORDER BY
            CASE WHEN LOWER(p.first_name) LIKE $3 OR LOWER(p.last_name) LIKE $3 THEN 0 ELSE 1 END,
            p.last_name, p.first_name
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
        subtitle: row.3.map(|u| format!("Unit {}", u)),
        icon: Some("user".to_string()),
        score: 1.0 - (i as f64 * 0.1),
    })
    .collect()
}

async fn suggest_vehicles(pool: &PgPool, property_id: &str, query: &str, limit: i32) -> Vec<ParamSuggestion> {
    sqlx::query_as::<_, (String, String, Option<String>, Option<String>, Option<String>)>(
        r#"
        SELECT v.id, v.plate, v.make, v.model,
            (SELECT p.first_name || ' ' || p.last_name FROM persons p WHERE p.id = v.person_id)
        FROM parking_vehicles v
        WHERE v.property_id = $1
          AND (LOWER(v.plate) LIKE $2
               OR LOWER(COALESCE(v.make, '')) LIKE $2
               OR LOWER(COALESCE(v.model, '')) LIKE $2)
        ORDER BY
            CASE WHEN LOWER(v.plate) LIKE $3 THEN 0 ELSE 1 END,
            v.plate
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
    .map(|(i, row)| {
        let desc = match (row.2.as_ref(), row.3.as_ref()) {
            (Some(make), Some(model)) => Some(format!("{} {}", make, model)),
            (Some(make), None) => Some(make.clone()),
            _ => row.4.clone(),
        };
        ParamSuggestion {
            value: row.0,
            label: row.1.to_uppercase(),
            subtitle: desc,
            icon: Some("car".to_string()),
            score: 1.0 - (i as f64 * 0.1),
        }
    })
    .collect()
}

async fn suggest_passes(pool: &PgPool, property_id: &str, query: &str, limit: i32) -> Vec<ParamSuggestion> {
    sqlx::query_as::<_, (String, String, String, Option<String>)>(
        r#"
        SELECT pp.id, pp.pass_code, pp.category::text, u.label
        FROM parking_passes pp
        LEFT JOIN units u ON pp.unit_id = u.id
        WHERE pp.property_id = $1
          AND pp.status = 'active'
          AND (LOWER(pp.pass_code) LIKE $2 OR LOWER(u.label) LIKE $2)
        ORDER BY
            CASE WHEN LOWER(pp.pass_code) LIKE $3 THEN 0 ELSE 1 END,
            pp.created_at DESC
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
        label: format!("Pass {}", row.1),
        subtitle: row.3.map(|u| format!("{} - Unit {}", row.2, u)),
        icon: Some("ticket".to_string()),
        score: 1.0 - (i as f64 * 0.1),
    })
    .collect()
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

