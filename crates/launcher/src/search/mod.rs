//! Search module for the launcher.
//!
//! Provides entity search with fuzzy matching and smart ranking.
//!
//! ## Architecture
//!
//! Search uses a modular provider system where each module can register
//! its own SearchProvider to participate in launcher search:
//!
//! - `provider::SearchProvider` - Trait for modules to implement
//! - `registry::SearchRegistry` - Collects and calls providers in parallel
//! - `providers::*` - Built-in providers for core entities
//! - `grouping` - Groups results when there are many matches

mod deep_paths;
mod grouping;
mod models;
mod provider;
pub mod providers;
mod queries;
mod ranking;
mod registry;
mod tantivy;

pub use deep_paths::*;
pub use grouping::*;
pub use models::*;
pub use provider::*;
pub use queries::*;
pub use ranking::*;
pub use registry::*;
pub use tantivy::TantivyService;
