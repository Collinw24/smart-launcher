//! Smart Launcher Module
//!
//! A Spotlight/Alfred-style intelligent command palette for the Apartment CRM.
//!
//! ## Features
//! - Universal search across all entity types (units, persons, vehicles, passes)
//! - Smart ranking based on user behavior, property trends, and role relevance
//! - Zero-state suggestions (recent items, suggested items)
//! - Command palette for quick actions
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
//! - Recency (30%): Items accessed recently score higher
//! - Frequency (20%): Items accessed often score higher
//! - Trending (10%): Items popular across the property
//! - Role relevance (15%): Items matching user's role
//! - Text match quality (25%): How well the query matches

use async_trait::async_trait;
use axum::{routing::{get, post}, Router};
use sqlx::PgPool;

use crm_core::{
    EntityDefinition, EventDefinition, JobDefinition, JobError, JobResult, MetricDefinition,
    Module, ModuleError, NavigationEntry, Permission, QuickAction, RoleDefaults,
    RouteDefinition, SettingSection, DashboardCard,
};

pub mod commands;
pub mod error;
pub mod search;
pub mod signals;

mod handlers;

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
        RoleDefaults {
            super_admin: vec!["launcher.search", "launcher.commands"],
            property_admin: vec!["launcher.search", "launcher.commands"],
            property_staff: vec!["launcher.search", "launcher.commands"],
            enforcement: vec!["launcher.search", "launcher.commands"],
        }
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
                id: "launcher.search",
                name: "Search Performed",
                description: "User performed a search",
                payload_schema: vec![],
            },
            EventDefinition {
                id: "launcher.select",
                name: "Result Selected",
                description: "User selected a search result",
                payload_schema: vec![],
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
        Router::new()
            // Search entities
            .route("/search", get(handlers::search))
            // Zero-state suggestions
            .route("/suggestions", get(handlers::suggestions))
            // Record search selection (for learning)
            .route("/select", post(handlers::select))
            // Record entity access (for learning)
            .route("/access", post(handlers::access))
            .with_state(pool)
    }

    // =========================================================================
    // 8. BACKGROUND JOBS
    // =========================================================================

    fn jobs(&self) -> Vec<JobDefinition> {
        // Could add a job to prune old access logs
        vec![]
    }

    async fn run_job(&self, _job_id: &str, _pool: &PgPool) -> Result<JobResult, JobError> {
        Err(JobError::NotFound)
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
pub fn router(pool: PgPool) -> Router {
    LauncherModule.api_router(pool)
}
