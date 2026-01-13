//! Adaptive ranking system for the Smart Launcher.
//!
//! Provides multi-layered signals that learn from user behavior:
//! - Per-user: Entity type biases and sequence patterns
//! - Per-role: Aggregated preferences from all users in a role
//! - Per-property: Trending items across all users
//!
//! The system improves ranking over time through implicit feedback loops.

pub mod fallback;
pub mod feedback;
pub mod jobs;
pub mod loader;
pub mod sequences;
pub mod signals;

pub use fallback::maybe_inject_commands;
pub use feedback::FeedbackProcessor;
pub use loader::load_adaptive_context;
pub use sequences::predict_next_type;
pub use signals::{AdaptiveContext, AdaptiveUserSignals, PropertyTrending, RoleWeights};
