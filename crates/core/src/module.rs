//! The Module trait - the core contract that all modules must implement.
//!
//! Every module in the CRM must implement this trait. The Rust compiler enforces
//! this contract at compile time.

use async_trait::async_trait;
use axum::Router;
use sqlx::PgPool;

use crate::{
    commands::CommandDefinition,
    entities::EntityDefinition,
    errors::{JobError, ModuleError},
    event_bus::EventHandlerDefinition,
    events::EventDefinition,
    jobs::{JobDefinition, JobResult},
    metrics::MetricDefinition,
    navigation::{DashboardCard, NavigationEntry, QuickAction},
    permissions::{Permission, RoleDefaults},
    routes::RouteDefinition,
    settings::SettingSection,
};

/// The Module trait defines the contract for all CRM modules.
///
/// Implementing this trait ensures a module integrates properly with:
/// - The frontend (navigation, routes, quick actions, dashboard)
/// - The permission system
/// - The event/automation system
/// - The job scheduler
/// - The metrics system
///
/// # Example
///
/// ```ignore
/// pub struct ParkingModule;
///
/// #[async_trait]
/// impl Module for ParkingModule {
///     fn id(&self) -> &'static str { "parking" }
///     fn name(&self) -> &'static str { "Parking & Access" }
///     fn version(&self) -> &'static str { "0.1.0" }
///     fn description(&self) -> &'static str { "Manage parking permits and enforcement" }
///     // ... implement all trait methods
/// }
/// ```
#[async_trait]
pub trait Module: Send + Sync + 'static {
    // =========================================================================
    // METADATA
    // =========================================================================

    /// Unique module identifier (e.g., "parking").
    /// Used for namespacing routes, events, settings, etc.
    fn id(&self) -> &'static str;

    /// Human-readable module name (e.g., "Parking & Access").
    fn name(&self) -> &'static str;

    /// Semantic version string.
    fn version(&self) -> &'static str;

    /// Brief description of what the module does.
    fn description(&self) -> &'static str;

    // =========================================================================
    // 1. DOMAIN ENTITIES
    // =========================================================================

    /// Define the domain entities (database tables) this module owns.
    ///
    /// Used for documentation, introspection, and schema validation.
    fn entities(&self) -> Vec<EntityDefinition>;

    // =========================================================================
    // 2. PERMISSIONS
    // =========================================================================

    /// Define permissions that control access to module features.
    ///
    /// Use dot notation: `module.resource.action`
    fn permissions(&self) -> Vec<Permission>;

    /// Define which permissions each role gets by default.
    fn role_defaults(&self) -> RoleDefaults;

    // =========================================================================
    // 3. UI ROUTES
    // =========================================================================

    /// Define frontend routes for this module.
    ///
    /// The frontend auto-generates navigation from these definitions.
    fn routes(&self) -> Vec<RouteDefinition>;

    // =========================================================================
    // 4. NAVIGATION + QUICK ACTIONS + COMMANDS
    // =========================================================================

    /// Define sidebar navigation entry.
    ///
    /// Return `None` if this module shouldn't appear in the sidebar.
    fn navigation(&self) -> Option<NavigationEntry>;

    /// Define quick actions for the command palette (Cmd+K).
    fn quick_actions(&self) -> Vec<QuickAction>;

    /// Define dashboard cards.
    fn dashboard_cards(&self) -> Vec<DashboardCard>;

    /// Define commands for the Smart Launcher.
    ///
    /// Commands can be:
    /// - Global: Always available (e.g., "New Guest Pass")
    /// - Contextual: Only shown on certain pages (e.g., "Add resident to this unit")
    /// - Parameterized: Accept user input (e.g., "> guest pass for Unit 204")
    ///
    /// Commands are automatically aggregated from all modules and filtered
    /// based on user permissions and current context.
    fn commands(&self) -> Vec<CommandDefinition> {
        vec![]
    }

    // =========================================================================
    // 5. DOMAIN EVENTS
    // =========================================================================

    /// Define events this module emits.
    ///
    /// Events are used for:
    /// - Activity timeline
    /// - Audit log
    /// - Automations
    /// - Cross-module communication
    fn events(&self) -> Vec<EventDefinition>;

    /// Define event handlers for cross-module events.
    ///
    /// This allows modules to react to events emitted by other modules.
    /// For example, the parking module can listen to "leasing.lease.executed"
    /// to auto-create parking passes when a lease is approved.
    ///
    /// Default implementation returns empty vec (no handlers).
    fn event_handlers(&self) -> Vec<EventHandlerDefinition> {
        vec![]
    }

    // =========================================================================
    // 6. SETTINGS
    // =========================================================================

    /// Define configurable settings for this module.
    ///
    /// Settings appear in Property Settings and can be changed by admins.
    fn settings(&self) -> Vec<SettingSection>;

    // =========================================================================
    // 7. API SURFACE
    // =========================================================================

    /// Return the Axum router for this module's API endpoints.
    ///
    /// Routes are automatically prefixed with `/api/{module_id}`.
    fn api_router(&self, pool: PgPool) -> Router;

    // =========================================================================
    // 8. BACKGROUND JOBS
    // =========================================================================

    /// Define background jobs this module provides.
    fn jobs(&self) -> Vec<JobDefinition>;

    /// Execute a background job by ID.
    async fn run_job(&self, job_id: &str, pool: &PgPool) -> Result<JobResult, JobError>;

    // =========================================================================
    // 9. METRICS
    // =========================================================================

    /// Define metrics and KPIs for this module.
    fn metrics(&self) -> Vec<MetricDefinition>;

    // =========================================================================
    // 10. LIFECYCLE
    // =========================================================================

    /// Called when the module is registered.
    ///
    /// Use this to run migrations, initialize state, etc.
    async fn on_register(&self, pool: &PgPool) -> Result<(), ModuleError>;

    /// Called when the server is shutting down.
    ///
    /// Use this to clean up resources.
    async fn on_shutdown(&self) -> Result<(), ModuleError>;
}

/// Metadata about a registered module.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ModuleInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub description: &'static str,
}

impl<M: Module + ?Sized> From<&M> for ModuleInfo {
    fn from(module: &M) -> Self {
        Self {
            id: module.id(),
            name: module.name(),
            version: module.version(),
            description: module.description(),
        }
    }
}
