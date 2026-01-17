//! Search provider trait for modular entity search.
//!
//! Modules implement SearchProvider to participate in launcher search.
//! The SearchRegistry collects providers and calls them in parallel.
//!
//! # Example
//!
//! ```ignore
//! use async_trait::async_trait;
//! use launcher::search::{SearchProvider, SearchResult};
//!
//! #[derive(Debug)]
//! pub struct ProductSearchProvider;
//!
//! #[async_trait]
//! impl SearchProvider for ProductSearchProvider {
//!     fn module_id(&self) -> &'static str {
//!         "products"
//!     }
//!
//!     fn entity_types(&self) -> Vec<String> {
//!         vec!["product".to_string(), "category".to_string()]
//!     }
//!
//!     async fn search(
//!         &self,
//!         pool: &PgPool,
//!         scope_id: &str,
//!         query: &str,
//!         limit: i32,
//!     ) -> Result<Vec<SearchResult>, LauncherError> {
//!         // Query your database and return SearchResult items
//!         Ok(vec![])
//!     }
//! }
//! ```

use async_trait::async_trait;
use sqlx::PgPool;
use std::fmt::Debug;

use super::models::{DeepPath, SearchResult};
use crate::error::LauncherError;

/// Trait for search providers that contribute results to the launcher.
///
/// Implement this trait to add your entities to the smart launcher search.
/// The registry calls all providers in parallel with timeout protection.
#[async_trait]
pub trait SearchProvider: Send + Sync + Debug {
    /// Unique module identifier (e.g., "products", "customers", "orders").
    fn module_id(&self) -> &'static str;

    /// Entity types this provider can search (e.g., ["product", "category"]).
    fn entity_types(&self) -> Vec<String>;

    /// Search for entities matching the query.
    ///
    /// # Arguments
    /// * `pool` - Database connection pool
    /// * `scope_id` - Scope identifier (tenant, organization, property, etc.)
    /// * `query` - Search query string
    /// * `limit` - Maximum number of results to return
    ///
    /// # Returns
    /// Vector of search results, ordered by relevance
    async fn search(
        &self,
        pool: &PgPool,
        scope_id: &str,
        query: &str,
        limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError>;

    /// Get deep paths for an entity type.
    ///
    /// Deep paths are sub-destinations within an entity (tabs, actions, etc.).
    /// Override this to provide navigation shortcuts for your entities.
    fn deep_paths(&self, _entity_type: &str) -> Vec<DeepPath> {
        vec![]
    }

    /// Get suggested items for zero-state (when no query is entered).
    ///
    /// Override this to provide context-aware suggestions when the launcher opens.
    async fn suggestions(
        &self,
        _pool: &PgPool,
        _scope_id: &str,
        _limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        Ok(vec![])
    }

    /// Priority for result ordering (higher = shown first).
    /// Default is 100. Use higher values for more important providers.
    fn priority(&self) -> i32 {
        100
    }

    /// Whether this provider supports fuzzy matching.
    fn supports_fuzzy(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct MockProvider;

    #[async_trait]
    impl SearchProvider for MockProvider {
        fn module_id(&self) -> &'static str {
            "mock"
        }

        fn entity_types(&self) -> Vec<String> {
            vec!["item".to_string()]
        }

        async fn search(
            &self,
            _pool: &PgPool,
            _scope_id: &str,
            _query: &str,
            _limit: i32,
        ) -> Result<Vec<SearchResult>, LauncherError> {
            Ok(vec![SearchResult::new(
                "1",
                "item",
                "Test Item",
                "/items/1",
            )])
        }
    }

    #[test]
    fn test_provider_defaults() {
        let provider = MockProvider;
        assert_eq!(provider.module_id(), "mock");
        assert_eq!(provider.entity_types(), vec!["item".to_string()]);
        assert_eq!(provider.priority(), 100);
        assert!(provider.supports_fuzzy());
        assert!(provider.deep_paths("item").is_empty());
    }
}
