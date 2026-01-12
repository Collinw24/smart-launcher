//! Search module for the launcher.
//!
//! Provides entity search with fuzzy matching and smart ranking.

mod deep_paths;
mod models;
mod queries;
mod ranking;

pub use deep_paths::*;
pub use models::*;
pub use queries::*;
pub use ranking::*;
