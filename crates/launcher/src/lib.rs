//! Smart Launcher Module
//!
//! A Spotlight/Alfred-style intelligent command palette for the Apartment CRM.
//!
//! ## Features
//! - Universal search across all entity types (units, persons, vehicles, passes)
//! - Smart ranking based on user behavior, property trends, and role relevance
//! - Zero-state suggestions (recent items, suggested items)
//! - Command palette for quick actions
//! - Action grammar: `"204 /note Leaking faucet"` → entity + action + payload
//!
//! ## Architecture
//!
//! The launcher is implemented as a full module that learns from user behavior
//! to provide increasingly personalized search results. It tracks:
//! - Search queries and selections
//! - Entity access patterns
//! - Property-wide trends
//!
//! This data powers a ranking algorithm that considers:
//! - Frecency (40%): Firefox/VS Code-style combined recency+frequency
//! - Trending (8%): Items popular across the property
//! - Role relevance (12%): Items matching user's role
//! - Text match quality (25%): How well the query matches
//! - Session context (10%): What the user is currently working on
//! - Temporal (5%): Time-of-day patterns

use async_trait::async_trait;
use axum::extract::FromRef;
use axum::{routing::{get, post}, Router};
use sqlx::PgPool;
use std::sync::Arc;

use crm_core::{
    DashboardCard, EntityDefinition, EventDefinition, JobDefinition, JobError, JobResult,
    JobTrigger, MetricDefinition, Module, ModuleError, NavigationEntry, Permission,
    QuickAction, RoleDefaults, RouteDefinition, SettingSection,
};

pub mod adaptive;
pub mod cache;
pub mod capabilities;
pub mod commands;
pub mod context;
pub mod error;
pub mod grammar;
pub mod intent;
pub mod prefetch;
pub mod search;
pub mod settings;
pub mod signals;

mod handlers;

use crate::search::{SearchRegistry, TantivyService, providers::{CoreSearchProvider, LeasingSearchProvider, ParkingSearchProvider, TeamSearchProvider}};

/// Create the default search registry with all built-in providers.
pub fn create_search_registry() -> SearchRegistry {
    let mut registry = SearchRegistry::new();
    registry.register(Arc::new(CoreSearchProvider::new()));
    registry.register(Arc::new(ParkingSearchProvider::new()));
    registry.register(Arc::new(LeasingSearchProvider::new()));
    registry.register(Arc::new(TeamSearchProvider::new()));
    registry
}

/// Combined state for launcher handlers (pool + cache for adaptive learning + search).
#[derive(Clone)]
pub struct LauncherState {
    pub pool: PgPool,
    pub cache: cache::Cache,
    pub tantivy: Arc<TantivyService>,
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

/// The Smart Launcher module.
pub struct LauncherModule;

#[async_trait]
impl Module for LauncherModule {
    // =========================================================================
    // METADATA
    // =========================================================================

    fn id(&self) -> &'static str {
        "launcher"
    }

    fn name(&self) -> &'static str {
        "Smart Launcher"
    }

    fn version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &'static str {
        "Intelligent search and command palette"
    }

    // =========================================================================
    // 1. DOMAIN ENTITIES
    // =========================================================================

    fn entities(&self) -> Vec<EntityDefinition> {
        // The launcher uses tables for learning but doesn't own domain entities
        // that users interact with directly
        vec![]
    }

    // =========================================================================
    // 2. PERMISSIONS
    // =========================================================================

    fn permissions(&self) -> Vec<Permission> {
        vec![
            Permission {
                key: "launcher.search",
                description: "Use the smart launcher search",
                group: "Launcher",
            },
            Permission {
                key: "launcher.commands",
                description: "Execute launcher commands",
                group: "Launcher",
            },
        ]
    }

    fn role_defaults(&self) -> RoleDefaults {
        RoleDefaults::all(vec!["launcher.search", "launcher.commands"])
    }

    // =========================================================================
    // 3. UI ROUTES
    // =========================================================================

    fn routes(&self) -> Vec<RouteDefinition> {
        // Launcher is a global component, not a page route
        vec![]
    }

    // =========================================================================
    // 4. NAVIGATION + QUICK ACTIONS
    // =========================================================================

    fn navigation(&self) -> Option<NavigationEntry> {
        // Launcher is accessed via Cmd+K, not navigation
        None
    }

    fn quick_actions(&self) -> Vec<QuickAction> {
        // Quick actions are dynamically generated based on user permissions
        vec![]
    }

    fn dashboard_cards(&self) -> Vec<DashboardCard> {
        // Launcher doesn't have dashboard cards
        vec![]
    }

    // =========================================================================
    // 5. DOMAIN EVENTS
    // =========================================================================

    fn events(&self) -> Vec<EventDefinition> {
        vec![
            EventDefinition {
                key: "launcher.search",
                description: "User performed a search",
                payload: vec![],
                timeline_message: None,
            },
            EventDefinition {
                key: "launcher.select",
                description: "User selected a search result",
                payload: vec![],
                timeline_message: None,
            },
        ]
    }

    // =========================================================================
    // 6. SETTINGS
    // =========================================================================

    fn settings(&self) -> Vec<SettingSection> {
        // Launcher settings could include personalization preferences
        vec![]
    }

    // =========================================================================
    // 7. API SURFACE
    // =========================================================================

    fn api_router(&self, pool: PgPool) -> Router {
        let redis_url = std::env::var("REDIS_URL").ok();
        let cache = futures::executor::block_on(cache::Cache::new(redis_url.as_deref()));
        let tantivy = Arc::new(TantivyService::new());
        let state = LauncherState { pool, cache, tantivy };
        router().with_state(state)
    }

    // =========================================================================
    // 8. BACKGROUND JOBS
    // =========================================================================

    fn jobs(&self) -> Vec<JobDefinition> {
        vec![
            JobDefinition {
                id: "launcher.aggregate-role-stats",
                description: "Aggregate per-role entity preferences from access logs",
                trigger: JobTrigger::Scheduled { cron: "0 3 * * *" },
            },
            JobDefinition {
                id: "launcher.decay-trending",
                description: "Apply time decay to trending scores",
                trigger: JobTrigger::Scheduled { cron: "0 * * * *" },
            },
            JobDefinition {
                id: "launcher.cleanup-signals",
                description: "Clean up old adaptive signals",
                trigger: JobTrigger::Scheduled { cron: "0 4 * * 0" },
            },
            JobDefinition {
                id: "launcher.reindex-search",
                description: "Rebuild Tantivy search indices for all properties",
                trigger: JobTrigger::Manual,
            },
        ]
    }

    async fn run_job(&self, job_id: &str, pool: &PgPool) -> Result<JobResult, JobError> {
        let redis_url = std::env::var("REDIS_URL").ok();
        let cache = cache::Cache::new(redis_url.as_deref()).await;

        match job_id {
            "launcher.aggregate-role-stats" => {
                adaptive::jobs::aggregate_role_stats(pool, &cache).await
            }
            "launcher.decay-trending" => {
                adaptive::jobs::decay_trending(pool, &cache).await
            }
            "launcher.cleanup-signals" => {
                adaptive::jobs::cleanup_old_signals(&cache).await
            }
            "launcher.reindex-search" => {
                // Reindex is triggered via API endpoint since TantivyService is in-memory
                // and needs to be the same instance used by handlers
                Ok(JobResult {
                    success: true,
                    items_processed: 0,
                    message: Some("Use POST /launcher/reindex to trigger reindexing".to_string()),
                    duration_ms: 0,
                })
            }
            _ => Err(JobError::NotFound(format!(
                "Job '{}' not found in launcher module",
                job_id
            ))),
        }
    }

    // =========================================================================
    // 9. METRICS
    // =========================================================================

    fn metrics(&self) -> Vec<MetricDefinition> {
        // Could track search performance metrics
        vec![]
    }

    // =========================================================================
    // 10. LIFECYCLE
    // =========================================================================

    async fn on_register(&self, _pool: &PgPool) -> Result<(), ModuleError> {
        tracing::info!("Smart Launcher module registered");
        Ok(())
    }

    async fn on_shutdown(&self) -> Result<(), ModuleError> {
        tracing::info!("Smart Launcher module shutting down");
        Ok(())
    }
}

/// Create the launcher module router.
/// Returns a router that requires LauncherState (pool + cache for adaptive learning).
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
