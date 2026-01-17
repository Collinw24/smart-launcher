//! Smart Launcher - Intelligent Command Palette Framework
//!
//! A Spotlight/Alfred-style intelligent command palette that learns from user behavior.
//!
//! ## Features
//!
//! - **Universal Search**: Federated search across any entity types you define
//! - **Adaptive Ranking**: Multi-signal ranking that learns from user behavior
//! - **Intent Detection**: Natural language query understanding
//! - **Zero-State Suggestions**: Smart suggestions when the launcher opens
//! - **Action Grammar**: `"204 /note Leaking faucet"` → entity + action + payload
//!
//! ## Quick Start
//!
//! ```ignore
//! use launcher::{SearchRegistry, SearchProvider, LauncherState};
//!
//! // 1. Implement SearchProvider for your entities
//! #[derive(Debug)]
//! struct ProductProvider;
//!
//! #[async_trait]
//! impl SearchProvider for ProductProvider {
//!     fn module_id(&self) -> &'static str { "products" }
//!     fn entity_types(&self) -> Vec<String> { vec!["product".into()] }
//!
//!     async fn search(&self, pool: &PgPool, scope_id: &str, query: &str, limit: i32)
//!         -> Result<Vec<SearchResult>, LauncherError> {
//!         // Your search implementation
//!         Ok(vec![])
//!     }
//! }
//!
//! // 2. Register your providers
//! let mut registry = SearchRegistry::new();
//! registry.register(Arc::new(ProductProvider));
//!
//! // 3. Create the launcher router
//! let router = launcher::router();
//! ```
//!
//! ## Ranking Algorithm
//!
//! The launcher uses a multi-signal ranking algorithm:
//!
//! - **Frecency (40%)**: Firefox/VS Code-style combined recency+frequency
//! - **Text Match (25%)**: How well the query matches the result
//! - **Role Relevance (12%)**: Items matching user's role preferences
//! - **Session Context (10%)**: What the user is currently working on
//! - **Trending (8%)**: Items popular across the scope/organization
//! - **Temporal (5%)**: Time-of-day patterns

use axum::extract::FromRef;
use axum::{
    routing::{get, post},
    Router,
};
use sqlx::PgPool;
use std::sync::Arc;

pub mod adaptive;
pub mod cache;
pub mod capabilities;
pub mod commands;
pub mod context;
pub mod error;
pub mod grammar;
pub mod intent;
pub mod nlu_handlers;
pub mod prefetch;
pub mod search;
pub mod session;
pub mod settings;
pub mod signals;

mod handlers;

pub use commands::LauncherCommand;
pub use error::LauncherError;
pub use nlu_handlers::NluState;
pub use search::{
    DeepPath, MatchType, SearchParams, SearchProvider, SearchRegistry, SearchResponse,
    SearchResult, ScopeSignals, SuggestionsParams, SuggestionsResponse, TantivyService,
    UserSignals,
};
pub use settings::{SearchableSetting, SettingsProvider, SettingsRegistry};

/// Combined state for launcher handlers.
///
/// Contains the database pool, adaptive learning cache, and search index.
#[derive(Clone)]
pub struct LauncherState {
    pub pool: PgPool,
    pub cache: cache::Cache,
    pub tantivy: Arc<TantivyService>,
    pub registry: Arc<SearchRegistry>,
}

impl FromRef<LauncherState> for PgPool {
    fn from_ref(state: &LauncherState) -> Self {
        state.pool.clone()
    }
}

impl FromRef<LauncherState> for cache::Cache {
    fn from_ref(state: &LauncherState) -> Self {
        state.cache.clone()
    }
}

impl FromRef<LauncherState> for Arc<TantivyService> {
    fn from_ref(state: &LauncherState) -> Self {
        state.tantivy.clone()
    }
}

impl FromRef<LauncherState> for Arc<SearchRegistry> {
    fn from_ref(state: &LauncherState) -> Self {
        state.registry.clone()
    }
}

/// Create the launcher API router.
///
/// The router provides these endpoints:
///
/// - `GET /search` - Search across all registered providers
/// - `GET /suggestions` - Get zero-state suggestions
/// - `POST /select` - Record a selection for learning
/// - `POST /access` - Record an entity access for learning
/// - `GET /ws` - WebSocket for real-time prefetching
pub fn router() -> Router<LauncherState> {
    Router::new()
        .route("/search", get(handlers::search))
        .route("/suggestions", get(handlers::suggestions))
        .route("/suggest-params", get(handlers::suggest_params))
        .route("/select", post(handlers::select))
        .route("/access", post(handlers::access))
        .route("/command-executed", post(handlers::command_executed))
        .route("/cleanup", post(handlers::cleanup))
        .route("/reindex", post(handlers::reindex))
        .route("/index-status", get(handlers::index_status))
        .route("/sync-entity", post(handlers::sync_entity))
        .route("/ws", get(prefetch::ws_handler))
}

/// Create launcher state with the provided registry and database pool.
///
/// # Example
///
/// ```ignore
/// let mut registry = SearchRegistry::new();
/// registry.register(Arc::new(MyProvider));
///
/// let state = launcher::create_state(pool, registry).await;
/// let app = launcher::router().with_state(state);
/// ```
pub async fn create_state(pool: PgPool, registry: SearchRegistry) -> LauncherState {
    let redis_url = std::env::var("REDIS_URL").ok();
    let cache = cache::Cache::new(redis_url.as_deref()).await;
    let tantivy = Arc::new(TantivyService::new());

    LauncherState {
        pool,
        cache,
        tantivy,
        registry: Arc::new(registry),
    }
}

/// Create a launcher router with the provided state.
///
/// This is a convenience function that creates the router and applies state.
pub async fn create_router(pool: PgPool, registry: SearchRegistry) -> Router {
    let state = create_state(pool, registry).await;
    router().with_state(state)
}

/// Create an NLU-enabled router with the provided state and NLU configuration.
///
/// # Example
///
/// ```ignore
/// use nlu::{ProviderRegistry, ActionRegistry};
///
/// let mut providers = ProviderRegistry::new();
/// providers.register(Arc::new(MyClaudeProvider::new(api_key)));
///
/// let mut actions = ActionRegistry::new();
/// actions.register(Arc::new(CreateOrderAction));
///
/// let router = nlu_router(NluState {
///     providers: Arc::new(providers),
///     actions: Arc::new(actions),
/// });
///
/// // Merge with main launcher router
/// let app = launcher::router()
///     .merge(router)
///     .with_state(state);
/// ```
pub fn nlu_router() -> Router<LauncherState> {
    Router::new()
        .route("/nlu/parse", post(nlu_handlers::parse_command))
        .route("/nlu/execute", post(nlu_handlers::execute_plan))
        .route("/nlu/actions", get(nlu_handlers::list_actions))
}
