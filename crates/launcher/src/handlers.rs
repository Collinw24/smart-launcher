//! HTTP handlers for the launcher API.
//!
//! These handlers provide a complete launcher API. To use them, you need to:
//!
//! 1. Register your SearchProviders with a SearchRegistry
//! 2. Create LauncherState with your registry
//! 3. Mount the router on your application
//!
//! ## Authentication
//!
//! These handlers expect authentication to be handled by your application's
//! middleware layer. The handlers use Extension<CurrentUser> for user context.
//! You should add middleware that validates authentication and injects CurrentUser.
//!
//! ## Example
//!
//! ```ignore
//! use axum::Extension;
//! use launcher::{router, create_state, SearchRegistry};
//!
//! // Your auth middleware should inject this
//! #[derive(Clone)]
//! pub struct CurrentUser {
//!     pub id: String,
//!     pub role: String,
//!     pub scope_ids: Vec<String>, // Scopes user can access
//! }
//!
//! let registry = SearchRegistry::new();
//! // ... register providers ...
//!
//! let state = create_state(pool, registry).await;
//! let app = router()
//!     .with_state(state)
//!     .layer(your_auth_middleware());
//! ```

use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
    Extension, Json,
};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::collections::HashMap;
use uuid::Uuid;

use crate::{
    adaptive::feedback::FeedbackProcessor,
    capabilities::{check_action_permission, default_permissions_for_role},
    commands::{filter_commands, get_commands, get_quick_actions, LauncherCommand},
    error::LauncherError,
    grammar::{parse_query, ParsedQuery},
    intent::{analyze_query_full, Intent, NavigationDestination},
    search::{
        apply_ranking, ActionContext, RankingContext, RankingWeights, SearchResult, UserRole,
    },
    signals::{load_property_signals, load_user_signals, record_access, record_selection},
    LauncherState,
};

// =============================================================================
// User Context
// =============================================================================

/// User context for the current request.
///
/// Your auth middleware should inject this via Extension.
#[derive(Debug, Clone)]
pub struct CurrentUser {
    pub id: Uuid,
    pub role: String,
    /// Scopes (e.g., property IDs, org IDs) this user can access.
    pub scope_ids: Vec<String>,
}

impl CurrentUser {
    /// Check if user has access to the given scope.
    pub fn has_scope_access(&self, scope_id: &str) -> bool {
        self.scope_ids.contains(&scope_id.to_string())
    }
}

// =============================================================================
// Request/Response Types
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct SearchParams {
    pub q: String,
    /// Scope ID (property_id, org_id, etc.)
    #[serde(alias = "property_id", alias = "org_id", alias = "tenant_id")]
    pub scope_id: String,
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
    #[serde(alias = "property_id", alias = "org_id", alias = "tenant_id")]
    pub scope_id: String,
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
    #[serde(alias = "property_id", alias = "org_id", alias = "tenant_id")]
    pub scope_id: String,
    pub user_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct AccessRequest {
    pub entity_type: String,
    pub entity_id: String,
    pub access_type: String,
    #[serde(alias = "property_id", alias = "org_id", alias = "tenant_id")]
    pub scope_id: String,
    pub user_id: Uuid,
}

#[derive(Debug, Deserialize)]
pub struct ParamSuggestParams {
    pub param_type: String,
    pub query: String,
    #[serde(alias = "property_id", alias = "org_id", alias = "tenant_id")]
    pub scope_id: String,
    #[serde(default = "default_param_limit")]
    pub limit: i32,
}

fn default_param_limit() -> i32 {
    8
}

#[derive(Debug, Deserialize)]
pub struct CommandExecutionRequest {
    pub command_id: String,
    #[serde(alias = "property_id", alias = "org_id", alias = "tenant_id")]
    pub scope_id: String,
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
    // Verify user has access to this scope
    if !user.has_scope_access(&params.scope_id) {
        return Err(LauncherError::Forbidden);
    }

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
                    NavigationDestination::Custom(path) => path.as_str(),
                };

                let nav_result = SearchResult::new(
                    format!("nav:{}", href),
                    "navigation",
                    format!("Go to {}", format_destination(&nav.destination)),
                    href.to_string(),
                )
                .with_icon("arrow-right")
                .with_score(1.0)
                .with_match_reason("intent");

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
                            && c.id.contains(&create.entity_type.to_lowercase())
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
                let search_query = if intent_match.remaining_query.is_empty() {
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
            let mut results = state
                .registry
                .search_all(&state.pool, &params.scope_id, entity, 5)
                .await;

            let personalized =
                apply_ranking_if_user(&state.pool, &state.cache, &params, &mut results).await;
            results.truncate(5);

            // Capability gate: only return action_context if user has permission
            let action_context = if let Some(target) = results.first() {
                let role_perms = get_action_permissions(&params.user_role);
                if check_action_permission(action, &target.entity_type, &role_perms).is_some() {
                    Some(ActionContext {
                        action: action.clone(),
                        payload: payload.clone(),
                        target_entity: Some(target.id.clone()),
                    })
                } else {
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
            let _ = (action, payload);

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

        ParsedQuery::Entity { ref identifier }
        | ParsedQuery::Search {
            text: ref identifier,
        } => {
            // Try Tantivy fast path if requested and index exists
            let mut results = if params.fast && state.tantivy.engine().has_index(&params.scope_id) {
                state
                    .tantivy
                    .search(&params.scope_id, identifier, params.limit as usize)
                    .unwrap_or_else(|e| {
                        tracing::warn!(error = %e, "Tantivy search failed, falling back to SQL");
                        vec![]
                    })
            } else {
                vec![]
            };

            // Fall back to SQL providers if Tantivy returned no results
            if results.is_empty() {
                results = state
                    .registry
                    .search_all(&state.pool, &params.scope_id, identifier, params.limit)
                    .await;
            }

            let personalized =
                apply_ranking_if_user(&state.pool, &state.cache, &params, &mut results).await;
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
    cache: &crate::cache::Cache,
    params: &SearchParams,
    results: &mut Vec<SearchResult>,
) -> bool {
    if let Some(user_id) = params.user_id {
        let user_signals = load_user_signals(pool, user_id, &params.scope_id)
            .await
            .unwrap_or_default();
        let property_signals = load_property_signals(pool, &params.scope_id)
            .await
            .unwrap_or_default();

        let role = params
            .user_role
            .as_deref()
            .map(|r| UserRole::new(r))
            .unwrap_or_default();

        // Load session context from Redis
        let session = crate::session::load_session(cache, user_id, &params.scope_id).await;

        let context = RankingContext {
            user_role: role,
            frecency_scores: user_signals.frecency,
            trending_ids: property_signals.trending,
            session,
            temporal: crate::context::TemporalContext::default(),
        };

        *results = apply_ranking(
            std::mem::take(results),
            &context,
            &RankingWeights::default(),
        );
        true
    } else {
        results.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        false
    }
}

/// Get zero-state suggestions (recent items, suggested items).
pub async fn suggestions(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Query(params): Query<SuggestionsParams>,
) -> Result<impl IntoResponse, LauncherError> {
    if !user.has_scope_access(&params.scope_id) {
        return Err(LauncherError::Forbidden);
    }

    let suggested = Vec::new();

    // Load recent items if user_id provided
    let recent = if let Some(user_id) = params.user_id {
        let recent_items =
            crate::signals::get_recent_items(&state.pool, user_id, &params.scope_id, 5).await?;
        // Convert to minimal SearchResults - extend with your entity resolver for richer data
        recent_items
            .into_iter()
            .map(|(id, entity_type)| {
                SearchResult::new(&id, &entity_type, &id, format!("/{}/{}", entity_type, id))
                    .with_match_reason("recent")
            })
            .collect()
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
    if !user.has_scope_access(&req.scope_id) {
        return Err(LauncherError::Forbidden);
    }

    // Record to Postgres for frecency scoring
    record_selection(
        &state.pool,
        req.user_id,
        &req.scope_id,
        &req.query,
        &req.selected_id,
        &req.selected_type,
    )
    .await?;

    // Also record as an access
    record_access(
        &state.pool,
        req.user_id,
        &req.scope_id,
        &req.selected_type,
        &req.selected_id,
        "search_click",
    )
    .await?;

    // Record to session context for ranking
    crate::session::record_session_access(
        &state.cache,
        req.user_id,
        &req.scope_id,
        &req.selected_type,
        &req.selected_id,
    )
    .await;

    // Emit Redis signals for adaptive learning
    let processor = FeedbackProcessor::new(state.cache.clone());
    let user_id_str = req.user_id.to_string();

    processor
        .on_selection(&user_id_str, &req.selected_type, &[])
        .await;

    let entity_key = format!("{}:{}", req.selected_type, req.selected_id);
    processor.bump_trending(&req.scope_id, &entity_key).await;

    Ok((StatusCode::OK, Json(serde_json::json!({"status": "ok"}))))
}

/// Record an entity access (page view, edit, etc).
pub async fn access(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Json(req): Json<AccessRequest>,
) -> Result<impl IntoResponse, LauncherError> {
    if !user.has_scope_access(&req.scope_id) {
        return Err(LauncherError::Forbidden);
    }

    record_access(
        &state.pool,
        req.user_id,
        &req.scope_id,
        &req.entity_type,
        &req.entity_id,
        &req.access_type,
    )
    .await?;

    // Record to session context for ranking
    crate::session::record_session_access(
        &state.cache,
        req.user_id,
        &req.scope_id,
        &req.entity_type,
        &req.entity_id,
    )
    .await;

    let processor = FeedbackProcessor::new(state.cache.clone());
    let user_id_str = req.user_id.to_string();

    processor
        .on_selection(&user_id_str, &req.entity_type, &[])
        .await;

    let entity_key = format!("{}:{}", req.entity_type, req.entity_id);
    processor.bump_trending(&req.scope_id, &entity_key).await;

    Ok((StatusCode::OK, Json(serde_json::json!({"status": "ok"}))))
}

/// POST /api/launcher/cleanup - Clean up old launcher data.
pub async fn cleanup(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
) -> Result<impl IntoResponse, LauncherError> {
    // Only super admins can run cleanup
    if user.role != "super_admin" && user.role != "admin" {
        return Err(LauncherError::Forbidden);
    }

    let retention_days = 90;
    let (searches_deleted, accesses_deleted) =
        crate::signals::cleanup_old_data(&state.pool, retention_days)
            .await
            .map_err(LauncherError::Database)?;

    tracing::info!(
        "Launcher cleanup: deleted {} searches, {} accesses (retention: {} days)",
        searches_deleted,
        accesses_deleted,
        retention_days
    );

    Ok((
        StatusCode::OK,
        Json(serde_json::json!({
            "status": "ok",
            "searches_deleted": searches_deleted,
            "accesses_deleted": accesses_deleted,
            "retention_days": retention_days
        })),
    ))
}

/// POST /api/launcher/command-executed - Record command execution for learning.
pub async fn command_executed(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Json(req): Json<CommandExecutionRequest>,
) -> Result<impl IntoResponse, LauncherError> {
    if !user.has_scope_access(&req.scope_id) {
        return Err(LauncherError::Forbidden);
    }

    record_access(
        &state.pool,
        req.user_id,
        &req.scope_id,
        "command",
        &req.command_id,
        "execution",
    )
    .await?;

    let processor = FeedbackProcessor::new(state.cache.clone());
    let user_id_str = req.user_id.to_string();

    processor.on_selection(&user_id_str, "command", &[]).await;

    let entity_key = format!("command:{}", req.command_id);
    processor.bump_trending(&req.scope_id, &entity_key).await;

    tracing::debug!(
        command_id = %req.command_id,
        user_id = %req.user_id,
        scope_id = %req.scope_id,
        "Command execution recorded"
    );

    Ok((StatusCode::OK, Json(serde_json::json!({"status": "ok"}))))
}

/// GET /api/launcher/suggest-params - Suggest values for command parameters.
pub async fn suggest_params(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Query(params): Query<ParamSuggestParams>,
) -> Result<impl IntoResponse, LauncherError> {
    if !user.has_scope_access(&params.scope_id) {
        return Err(LauncherError::Forbidden);
    }

    let query = params.query.trim();
    let limit = params.limit.min(20);

    // Search using the registry and filter by param_type
    let results = state
        .registry
        .search_all(&state.pool, &params.scope_id, query, limit)
        .await;

    let suggestions: Vec<ParamSuggestion> = results
        .into_iter()
        .filter(|r| r.entity_type == params.param_type)
        .map(ParamSuggestion::from)
        .collect();

    Ok(Json(ParamSuggestResponse { suggestions }))
}

// =============================================================================
// Tantivy Index Management
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct ReindexParams {
    #[serde(alias = "property_id", alias = "org_id", alias = "tenant_id")]
    pub scope_id: String,
}

#[derive(Debug, Serialize)]
pub struct ReindexResponse {
    pub status: String,
    pub documents_indexed: usize,
    pub duration_ms: u64,
}

/// POST /api/launcher/reindex - Rebuild Tantivy index for a scope.
pub async fn reindex(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Json(params): Json<ReindexParams>,
) -> Result<impl IntoResponse, LauncherError> {
    if !matches!(user.role.as_str(), "super_admin" | "admin") {
        return Err(LauncherError::Forbidden);
    }

    if !user.has_scope_access(&params.scope_id) {
        return Err(LauncherError::Forbidden);
    }

    let start = std::time::Instant::now();

    let count = state
        .tantivy
        .index_scope(&state.pool, &params.scope_id)
        .await?;

    let duration_ms = start.elapsed().as_millis() as u64;

    tracing::info!(
        scope_id = %params.scope_id,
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

/// GET /api/launcher/index-status - Check Tantivy index status.
pub async fn index_status(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Query(params): Query<ReindexParams>,
) -> Result<impl IntoResponse, LauncherError> {
    if !user.has_scope_access(&params.scope_id) {
        return Err(LauncherError::Forbidden);
    }

    let has_index = state.tantivy.engine().has_index(&params.scope_id);
    let doc_count = if has_index {
        state
            .tantivy
            .engine()
            .document_count(&params.scope_id)
            .unwrap_or(0)
    } else {
        0
    };

    Ok(Json(serde_json::json!({
        "scope_id": params.scope_id,
        "indexed": has_index,
        "document_count": doc_count
    })))
}

#[derive(Debug, Deserialize)]
pub struct SyncEntityParams {
    #[serde(alias = "property_id", alias = "org_id", alias = "tenant_id")]
    pub scope_id: String,
    pub entity_type: String,
    pub entity_id: String,
}

/// POST /api/launcher/sync-entity - Sync a single entity to the Tantivy index.
pub async fn sync_entity(
    State(state): State<LauncherState>,
    Extension(user): Extension<CurrentUser>,
    Json(params): Json<SyncEntityParams>,
) -> Result<impl IntoResponse, LauncherError> {
    if !user.has_scope_access(&params.scope_id) {
        return Err(LauncherError::Forbidden);
    }

    if !state.tantivy.engine().has_index(&params.scope_id) {
        return Ok(Json(serde_json::json!({
            "status": "skipped",
            "reason": "scope not indexed"
        })));
    }

    state
        .tantivy
        .sync_entity(
            &state.pool,
            &params.scope_id,
            &params.entity_type,
            &params.entity_id,
        )
        .await?;

    Ok(Json(serde_json::json!({
        "status": "ok",
        "entity_type": params.entity_type,
        "entity_id": params.entity_id
    })))
}

// =============================================================================
// Intent Detection Helpers
// =============================================================================

use crate::intent::{FullAnalysis, SearchFilter, SearchIntent};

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
                s.entity_type.clone(),
                if filters.is_empty() {
                    None
                } else {
                    Some(filters)
                },
                s.entity_hint.clone(),
            )
        }
        Intent::Create(c) => ("create", Some(c.entity_type.clone()), None, None),
        Intent::Navigate(_) => ("navigate", None, None, None),
        Intent::Action(a) => (
            "action",
            Some(a.action.clone()),
            None,
            a.target_hint.clone(),
        ),
        Intent::Help => ("help", None, None, None),
        Intent::Unknown => return None,
    };

    let extracted_entities: Vec<ExtractedEntityInfo> = analysis
        .extracted_entities
        .iter()
        .map(|e| ExtractedEntityInfo {
            entity_type: e.entity_type.clone(),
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
        NavigationDestination::Custom(s) => s.clone(),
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
    let effective_query = search_intent.entity_hint.as_deref().unwrap_or(search_query);

    let mut results = if let Some(ref entity_type) = search_intent.entity_type {
        let all_results = if effective_query.is_empty() {
            state
                .registry
                .search_all(&state.pool, &params.scope_id, "", params.limit)
                .await
        } else {
            state
                .registry
                .search_all(&state.pool, &params.scope_id, effective_query, params.limit)
                .await
        };

        all_results
            .into_iter()
            .filter(|r| &r.entity_type == entity_type)
            .collect::<Vec<_>>()
    } else {
        if effective_query.is_empty() {
            vec![]
        } else {
            state
                .registry
                .search_all(&state.pool, &params.scope_id, effective_query, params.limit)
                .await
        }
    };

    // Log filter intentions (actual filtering would need DB support)
    for filter in &search_intent.filters {
        match filter {
            SearchFilter::Status { value } => {
                tracing::debug!(status = %value, "Intent filter: status");
            }
            SearchFilter::Recent => {}
            SearchFilter::Overdue => {
                tracing::debug!("Intent filter: overdue");
            }
            _ => {}
        }
    }

    let personalized = apply_ranking_if_user(&state.pool, &state.cache, params, &mut results).await;
    results.truncate(params.limit as usize);

    let user_permissions = get_user_permissions(&params.user_role);
    let commands = if search_query.is_empty() {
        get_commands(&user_permissions)
            .into_iter()
            .filter(|c| {
                if let Some(ref et) = search_intent.entity_type {
                    c.id.contains(&et.to_lowercase())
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

// =============================================================================
// Permission Helpers
// =============================================================================

/// Get permissions from user role for command filtering.
///
/// Override this with your own permission system by wrapping the handlers
/// or providing custom commands via the commands module.
fn get_user_permissions(role: &Option<String>) -> Vec<String> {
    let role_str = role.as_deref().unwrap_or("user");
    match role_str.to_lowercase().as_str() {
        "super_admin" | "admin" => vec!["*".to_string()],
        "manager" => vec![
            "read".to_string(),
            "create".to_string(),
            "update".to_string(),
        ],
        _ => vec!["read".to_string()],
    }
}

/// Get action permissions from user role for grammar capability gating.
fn get_action_permissions(role: &Option<String>) -> Vec<String> {
    let role_str = role.as_deref().unwrap_or("user");
    default_permissions_for_role(role_str)
}
