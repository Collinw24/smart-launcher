//! Core module trait and types for the Smart Launcher.
//!
//! Every module must implement the `Module` trait. The Rust compiler enforces
//! this contract at compile time - miss a requirement and the code won't build.

pub mod auth;
pub mod commands;
pub mod entities;
pub mod errors;
pub mod event_bus;
pub mod events;
pub mod jobs;
pub mod metrics;
pub mod module;
pub mod navigation;
pub mod permissions;
pub mod registry;
pub mod routes;
pub mod settings;

// Re-export main types for convenience
pub use auth::{check_property_access, require_property_access, CurrentUser, PropertyAccessError};
pub use commands::{
    filter_contextual_commands, CommandCategory, CommandContext, CommandDefinition, CommandParam,
    EntityRefType, ParamSuggestion, ParamType,
};
pub use entities::{CoreEntity, CoreRelation, EntityDefinition, RelationType};
pub use errors::{JobError, ModuleError};
pub use event_bus::{
    EventBus, EventBusError, EventHandlerDefinition, EventHandlerFn, EventSubscription,
};
pub use events::{DomainEvent, EventDefinition, PayloadField};
pub use jobs::{JobDefinition, JobResult, JobTrigger};
pub use metrics::{MetricComputation, MetricDefinition, MetricType};
pub use module::Module;
pub use navigation::{
    ActionType, BadgeQuery, CardSize, DashboardCard, NavigationChild, NavigationEntry, QuickAction,
};
pub use permissions::{Permission, RoleDefaults};
pub use registry::{ModuleManifest, ModuleRegistry};
pub use routes::{Portal, RouteDefinition};
pub use settings::{SelectOption, SettingDefinition, SettingSection, SettingType};
