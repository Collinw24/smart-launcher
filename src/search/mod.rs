//! Search module for the launcher.
//!
//! Provides entity search with fuzzy matching and smart ranking.

mod models;
mod queries;
mod ranking;

pub use models::*;
pub use queries::*;
pub use ranking::*;
