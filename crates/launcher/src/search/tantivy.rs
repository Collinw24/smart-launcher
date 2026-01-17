//! Tantivy-powered search integration.
//!
//! Provides fast full-text search using Tantivy indices, complementing
//! the SQL-based search providers for improved latency.
//!
//! ## Usage
//!
//! The TantivyService wraps the search crate's SearchEngine and provides:
//! - Property-scoped indexing (multi-tenant)
//! - Lazy indexing on first search
//! - Entity type filtering
//!
//! ```ignore
//! use launcher::search::TantivyService;
//! use search::Document;
//!
//! let service = TantivyService::new();
//!
//! // Index documents
//! service.index_documents("property_123", vec![
//!     Document::new("product", "prod_1", "Widget", "/products/1"),
//! ])?;
//!
//! // Search
//! let results = service.search("property_123", "widget", 10)?;
//! ```

use search::{Document, SearchEngine, SearchHit};
use std::collections::{HashMap, HashSet};
use std::sync::RwLock;
use tracing::info;

use super::models::SearchResult;
use crate::error::LauncherError;

/// Service for Tantivy-powered search.
///
/// Manages search indices per scope (property, org, tenant) and provides
/// fast full-text search. Indices are built lazily via the indexing methods.
pub struct TantivyService {
    engine: SearchEngine,
    indexed_scopes: RwLock<HashSet<String>>,
}

impl TantivyService {
    /// Create a new in-memory Tantivy service.
    pub fn new() -> Self {
        Self {
            engine: SearchEngine::in_memory(),
            indexed_scopes: RwLock::new(HashSet::new()),
        }
    }

    /// Get the underlying search engine.
    pub fn engine(&self) -> &SearchEngine {
        &self.engine
    }

    /// Check if a scope has been indexed.
    pub fn is_indexed(&self, scope_id: &str) -> bool {
        self.indexed_scopes
            .read()
            .map(|set| set.contains(scope_id))
            .unwrap_or(false)
    }

    /// Mark a scope as indexed.
    pub fn mark_indexed(&self, scope_id: &str) {
        if let Ok(mut set) = self.indexed_scopes.write() {
            set.insert(scope_id.to_string());
        }
    }

    /// Search the Tantivy index for a scope.
    pub fn search(
        &self,
        scope_id: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        let hits = self
            .engine
            .search(scope_id, query, Some(limit))
            .map_err(|e| LauncherError::Internal(format!("Tantivy search error: {}", e)))?;

        Ok(hits.into_iter().map(SearchResult::from).collect())
    }

    /// Search with entity type filter.
    pub fn search_typed(
        &self,
        scope_id: &str,
        query: &str,
        entity_type: &str,
        limit: usize,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        let hits = self
            .engine
            .search_typed(scope_id, query, entity_type, Some(limit))
            .map_err(|e| LauncherError::Internal(format!("Tantivy search error: {}", e)))?;

        Ok(hits.into_iter().map(SearchResult::from).collect())
    }

    /// Index a batch of documents for a scope.
    pub fn index_documents(
        &self,
        scope_id: &str,
        documents: Vec<Document>,
    ) -> Result<usize, LauncherError> {
        let count = documents.len();
        if count == 0 {
            return Ok(0);
        }

        self.engine
            .index_documents(scope_id, documents)
            .map_err(|e| LauncherError::Internal(format!("Index error: {}", e)))?;

        info!(scope_id, count, "Indexed documents");
        Ok(count)
    }

    /// Index a single document.
    pub fn index_document(&self, scope_id: &str, document: Document) -> Result<(), LauncherError> {
        self.engine
            .index_document(scope_id, document)
            .map_err(|e| LauncherError::Internal(format!("Index error: {}", e)))
    }

    /// Remove a document from the index.
    pub fn remove_document(&self, scope_id: &str, entity_id: &str) -> Result<(), LauncherError> {
        self.engine
            .delete_document(scope_id, entity_id)
            .map_err(|e| LauncherError::Internal(format!("Delete error: {}", e)))
    }

    /// Clear the index for a scope.
    pub fn clear_scope(&self, scope_id: &str) -> Result<(), LauncherError> {
        self.engine
            .clear_index(scope_id)
            .map_err(|e| LauncherError::Internal(format!("Clear error: {}", e)))?;

        if let Ok(mut set) = self.indexed_scopes.write() {
            set.remove(scope_id);
        }

        Ok(())
    }

    /// Get index statistics for a scope.
    pub fn stats(&self, scope_id: &str) -> IndexStats {
        IndexStats {
            scope_id: scope_id.to_string(),
            is_indexed: self.is_indexed(scope_id),
            document_count: self.engine.document_count(scope_id).unwrap_or(0) as usize,
        }
    }

    /// Index all entities for a scope from the database.
    ///
    /// This is a stub that returns 0. Override this method or use the
    /// `index_documents` method directly with your own entity fetching logic.
    ///
    /// ## Example Implementation
    ///
    /// ```ignore
    /// pub async fn index_scope(
    ///     &self,
    ///     pool: &PgPool,
    ///     scope_id: &str,
    /// ) -> Result<usize, LauncherError> {
    ///     // Clear existing index
    ///     self.clear_scope(scope_id)?;
    ///
    ///     // Fetch products and convert to documents
    ///     let products = sqlx::query_as::<_, (String, String, Option<String>)>(
    ///         "SELECT id, name, description FROM products WHERE org_id = $1"
    ///     )
    ///     .bind(scope_id)
    ///     .fetch_all(pool)
    ///     .await?;
    ///
    ///     let docs: Vec<Document> = products.iter().map(|p| {
    ///         Document::new("product", &p.0, &p.1, format!("/products/{}", p.0))
    ///             .with_subtitle(p.2.clone())
    ///     }).collect();
    ///
    ///     let count = self.index_documents(scope_id, docs)?;
    ///     self.mark_indexed(scope_id);
    ///     Ok(count)
    /// }
    /// ```
    pub async fn index_scope(
        &self,
        _pool: &sqlx::PgPool,
        scope_id: &str,
    ) -> Result<usize, LauncherError> {
        tracing::debug!(scope_id = %scope_id, "index_scope: no-op (override for your domain)");
        Ok(0)
    }

    /// Sync a single entity to the index.
    ///
    /// This is a stub. Override this method or use `index_document` directly
    /// with your own entity fetching logic.
    ///
    /// ## Example Implementation
    ///
    /// ```ignore
    /// pub async fn sync_entity(
    ///     &self,
    ///     pool: &PgPool,
    ///     scope_id: &str,
    ///     entity_type: &str,
    ///     entity_id: &str,
    /// ) -> Result<(), LauncherError> {
    ///     match entity_type {
    ///         "product" => {
    ///             let product = sqlx::query_as::<_, (String, String, Option<String>)>(
    ///                 "SELECT id, name, description FROM products WHERE id = $1"
    ///             )
    ///             .bind(entity_id)
    ///             .fetch_optional(pool)
    ///             .await?;
    ///
    ///             if let Some(p) = product {
    ///                 let doc = Document::new("product", &p.0, &p.1, format!("/products/{}", p.0))
    ///                     .with_subtitle(p.2);
    ///                 self.index_document(scope_id, doc)?;
    ///             } else {
    ///                 self.remove_document(scope_id, entity_id)?;
    ///             }
    ///         }
    ///         _ => {}
    ///     }
    ///     Ok(())
    /// }
    /// ```
    pub async fn sync_entity(
        &self,
        _pool: &sqlx::PgPool,
        scope_id: &str,
        entity_type: &str,
        entity_id: &str,
    ) -> Result<(), LauncherError> {
        tracing::debug!(
            scope_id = %scope_id,
            entity_type = %entity_type,
            entity_id = %entity_id,
            "sync_entity: no-op (override for your domain)"
        );
        Ok(())
    }
}

impl Default for TantivyService {
    fn default() -> Self {
        Self::new()
    }
}

/// Statistics for a scope's index.
#[derive(Debug, Clone)]
pub struct IndexStats {
    pub scope_id: String,
    pub is_indexed: bool,
    pub document_count: usize,
}

impl From<SearchHit> for SearchResult {
    fn from(hit: SearchHit) -> Self {
        let icon = entity_type_icon(&hit.document.entity_type).to_string();
        SearchResult {
            id: hit.document.id,
            entity_type: hit.document.entity_type,
            title: hit.document.title,
            subtitle: hit.document.subtitle,
            icon,
            href: hit.document.href,
            score: hit.score as f64,
            match_reason: Some("tantivy".to_string()),
            deep_paths: Vec::new(),
            context_hint: None,
            metadata: HashMap::new(),
        }
    }
}

/// Get a default icon for an entity type.
/// Override this in your application for custom icons.
fn entity_type_icon(entity_type: &str) -> &'static str {
    match entity_type {
        "unit" | "apartment" | "suite" => "home",
        "person" | "user" | "customer" => "user",
        "vehicle" | "car" => "car",
        "pass" | "permit" => "ticket",
        "setting" | "config" => "settings",
        "command" | "action" => "terminal",
        "document" | "file" => "file-text",
        "product" | "item" => "package",
        "order" | "transaction" => "shopping-cart",
        _ => "file",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tantivy_service_new() {
        let service = TantivyService::new();
        assert!(!service.is_indexed("test_scope"));
    }

    #[test]
    fn test_mark_indexed() {
        let service = TantivyService::new();
        service.mark_indexed("test_scope");
        assert!(service.is_indexed("test_scope"));
    }

    #[test]
    fn test_index_and_search() {
        let service = TantivyService::new();

        let docs = vec![
            Document::new("product", "prod_1", "Widget Pro", "/products/1", "package"),
            Document::new("product", "prod_2", "Gadget Plus", "/products/2", "package"),
        ];

        service.index_documents("scope_1", docs).unwrap();

        let results = service.search("scope_1", "widget", 10).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].title, "Widget Pro");
    }

    #[test]
    fn test_entity_type_icon() {
        assert_eq!(entity_type_icon("person"), "user");
        assert_eq!(entity_type_icon("vehicle"), "car");
        assert_eq!(entity_type_icon("unknown"), "file");
    }
}
