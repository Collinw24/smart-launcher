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
//! - `ranking` - Multi-signal ranking algorithm
//! - `grouping` - Groups results when there are many matches
//!
//! ## Implementing a Provider
//!
//! ```ignore
//! use launcher::search::{SearchProvider, SearchResult};
//!
//! #[derive(Debug)]
//! pub struct MyProvider;
//!
//! #[async_trait]
//! impl SearchProvider for MyProvider {
//!     fn module_id(&self) -> &'static str { "my_module" }
//!     fn entity_types(&self) -> Vec<String> { vec!["item".into()] }
//!
//!     async fn search(&self, pool: &PgPool, scope_id: &str, query: &str, limit: i32)
//!         -> Result<Vec<SearchResult>, LauncherError> {
//!         // Your search logic here
//!         Ok(vec![])
//!     }
//! }
//! ```

mod grouping;
mod models;
mod provider;
mod queries;
mod ranking;
mod registry;
mod tantivy;

pub use grouping::*;
pub use models::*;
pub use provider::*;
pub use queries::*;
pub use ranking::*;
pub use registry::*;
pub use tantivy::TantivyService;
