//! Module registry for managing all registered modules.
//!
//! The registry handles module lifecycle and provides aggregated data for the frontend.

use std::collections::HashMap;
use std::sync::Arc;

use axum::Router;
use serde::Serialize;
use sqlx::PgPool;
use tracing::{error, info};

use crate::{
    commands::CommandDefinition,
    errors::ModuleError,
    event_bus::{EventBus, EventHandlerDefinition},
    module::{Module, ModuleInfo},
    navigation::{DashboardCard, NavigationEntry, QuickAction},
    permissions::{Permission, RoleDefaults},
    routes::RouteDefinition,
    settings::SettingSection,
};

/// The module registry holds all registered modules and provides access to their metadata.
pub struct ModuleRegistry {
    modules: HashMap<&'static str, Arc<dyn Module>>,
    pool: PgPool,
    event_bus: Arc<EventBus>,
}

impl ModuleRegistry {
    /// Create a new empty registry.
    pub fn new(pool: PgPool) -> Self {
        let event_bus = Arc::new(EventBus::new(pool.clone()));
        Self {
            modules: HashMap::new(),
            pool,
            event_bus,
        }
    }

    /// Get the event bus for emitting events.
    pub fn event_bus(&self) -> Arc<EventBus> {
        Arc::clone(&self.event_bus)
    }

    /// Register a module.
    ///
    /// This calls `on_register()` on the module to initialize it.
    pub async fn register<M: Module>(&mut self, module: M) -> Result<(), ModuleError> {
        let id = module.id();
        info!(module = id, "Registering module");

        // Initialize the module
        module.on_register(&self.pool).await?;

        // Store it
        self.modules.insert(id, Arc::new(module));
        info!(module = id, "Module registered successfully");

        Ok(())
    }

    /// Get a module by ID.
    pub fn get(&self, id: &str) -> Option<&Arc<dyn Module>> {
        self.modules.get(id)
    }

    /// Get all registered modules.
    pub fn all(&self) -> Vec<&Arc<dyn Module>> {
        self.modules.values().collect()
    }

    /// Get info about all registered modules.
    pub fn module_info(&self) -> Vec<ModuleInfo> {
        self.modules
            .values()
            .map(|m| ModuleInfo::from(m.as_ref()))
            .collect()
    }

    /// Build the combined API router for all modules.
    ///
    /// Each module's routes are nested under `/api/{module_id}`.
    pub fn build_router(&self) -> Router {
        let mut router = Router::new();

        for module in self.modules.values() {
            let module_router = module.api_router(self.pool.clone());
            router = router.nest(&format!("/{}", module.id()), module_router);
        }

        router
    }

    /// Get all navigation entries.
    pub fn navigation(&self) -> Vec<NavigationEntry> {
        let mut entries: Vec<_> = self
            .modules
            .values()
            .filter_map(|m| m.navigation())
            .collect();
        entries.sort_by_key(|e| e.order);
        entries
    }

    /// Get all quick actions.
    pub fn quick_actions(&self) -> Vec<QuickAction> {
        self.modules
            .values()
            .flat_map(|m| m.quick_actions())
            .collect()
    }

    /// Get all commands from all modules.
    pub fn commands(&self) -> Vec<CommandDefinition> {
        self.modules.values().flat_map(|m| m.commands()).collect()
    }

    /// Get all dashboard cards.
    pub fn dashboard_cards(&self) -> Vec<DashboardCard> {
        let mut cards: Vec<_> = self
            .modules
            .values()
            .flat_map(|m| m.dashboard_cards())
            .collect();
        cards.sort_by_key(|c| c.order);
        cards
    }

    /// Get all routes.
    pub fn routes(&self) -> Vec<RouteDefinition> {
        self.modules.values().flat_map(|m| m.routes()).collect()
    }

    /// Get all permissions.
    pub fn permissions(&self) -> Vec<Permission> {
        self.modules
            .values()
            .flat_map(|m| m.permissions())
            .collect()
    }

    /// Get all role defaults.
    pub fn role_defaults(&self) -> Vec<(&'static str, RoleDefaults)> {
        self.modules
            .values()
            .map(|m| (m.id(), m.role_defaults()))
            .collect()
    }

    /// Get all settings.
    pub fn settings(&self) -> HashMap<&'static str, Vec<SettingSection>> {
        self.modules
            .values()
            .map(|m| (m.id(), m.settings()))
            .collect()
    }

    /// Get all event handlers with their module IDs.
    pub fn event_handlers(&self) -> Vec<(&'static str, EventHandlerDefinition)> {
        self.modules
            .values()
            .flat_map(|m| {
                let id = m.id();
                m.event_handlers().into_iter().map(move |h| (id, h))
            })
            .collect()
    }

    /// Shutdown all modules.
    pub async fn shutdown(&self) {
        for module in self.modules.values() {
            if let Err(e) = module.on_shutdown().await {
                error!(module = module.id(), error = %e, "Error shutting down module");
            }
        }
    }
}

/// Aggregated module metadata for the frontend.
#[derive(Debug, Serialize)]
pub struct ModuleManifest {
    pub modules: Vec<ModuleInfo>,
    pub navigation: Vec<NavigationEntry>,
    pub quick_actions: Vec<QuickAction>,
    pub dashboard_cards: Vec<DashboardCard>,
    pub routes: Vec<RouteDefinition>,
    pub commands: Vec<CommandDefinition>,
}

impl From<&ModuleRegistry> for ModuleManifest {
    fn from(registry: &ModuleRegistry) -> Self {
        Self {
            modules: registry.module_info(),
            navigation: registry.navigation(),
            quick_actions: registry.quick_actions(),
            dashboard_cards: registry.dashboard_cards(),
            routes: registry.routes(),
            commands: registry.commands(),
        }
    }
}
