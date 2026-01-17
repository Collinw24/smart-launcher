//! Search engine implementation using Tantivy.
//!
//! The SearchEngine manages per-property indices, handling document
//! indexing and query execution with fuzzy matching support.

use crate::error::Result;
use crate::schema::{Document, SearchHit};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use tantivy::collector::TopDocs;
use tantivy::query::{BooleanQuery, FuzzyTermQuery, Occur, Query, TermQuery};
use tantivy::schema::Value;
use tantivy::schema::{
    Field, IndexRecordOption, Schema, TextFieldIndexing, TextOptions, STORED, STRING,
};
use tantivy::{Index, IndexReader, IndexWriter, ReloadPolicy, TantivyDocument, Term};
use tracing::{debug, info};

const HEAP_SIZE: usize = 50_000_000; // 50MB for indexing

/// Configuration for the search engine.
#[derive(Debug, Clone)]
pub struct SearchConfig {
    /// Base directory for persistent indices (None for in-memory)
    pub index_dir: Option<PathBuf>,
    /// Number of results to return by default
    pub default_limit: usize,
    /// Maximum edit distance for fuzzy matching
    pub fuzzy_distance: u8,
}

impl Default for SearchConfig {
    fn default() -> Self {
        Self {
            index_dir: None,
            default_limit: 10,
            fuzzy_distance: 1,
        }
    }
}

/// A property-specific search index.
struct PropertyIndex {
    index: Index,
    reader: IndexReader,
    writer: Arc<RwLock<IndexWriter>>,
    schema: Schema,
    fields: IndexFields,
}

/// Field handles for the schema.
#[derive(Clone)]
struct IndexFields {
    entity_type: Field,
    id: Field,
    title: Field,
    subtitle: Field,
    body: Field,
    keywords: Field,
    href: Field,
    icon: Field,
}

/// The main search engine.
///
/// Manages per-property Tantivy indices with support for both
/// in-memory and persistent storage.
pub struct SearchEngine {
    config: SearchConfig,
    indices: RwLock<HashMap<String, Arc<PropertyIndex>>>,
}

impl SearchEngine {
    /// Create a new search engine with the given configuration.
    pub fn new(config: SearchConfig) -> Self {
        Self {
            config,
            indices: RwLock::new(HashMap::new()),
        }
    }

    /// Create an in-memory search engine (for development/testing).
    pub fn in_memory() -> Self {
        Self::new(SearchConfig::default())
    }

    /// Create a persistent search engine with indices stored at the given path.
    pub fn persistent(base_dir: PathBuf) -> Self {
        Self::new(SearchConfig {
            index_dir: Some(base_dir),
            ..Default::default()
        })
    }

    /// Get or create an index for a property.
    fn get_or_create_index(&self, property_id: &str) -> Result<Arc<PropertyIndex>> {
        // Check if index already exists
        {
            let indices = self.indices.read();
            if let Some(index) = indices.get(property_id) {
                return Ok(Arc::clone(index));
            }
        }

        // Create new index
        let mut indices = self.indices.write();

        // Double-check after acquiring write lock
        if let Some(index) = indices.get(property_id) {
            return Ok(Arc::clone(index));
        }

        let property_index = self.create_property_index(property_id)?;
        let arc_index = Arc::new(property_index);
        indices.insert(property_id.to_string(), Arc::clone(&arc_index));

        info!(property_id, "Created new search index");
        Ok(arc_index)
    }

    fn create_property_index(&self, property_id: &str) -> Result<PropertyIndex> {
        let (schema, fields) = Self::build_schema();

        let index = match &self.config.index_dir {
            Some(base_dir) => {
                let index_path = base_dir.join(property_id);
                std::fs::create_dir_all(&index_path)?;
                Index::create_in_dir(&index_path, schema.clone())?
            }
            None => Index::create_in_ram(schema.clone()),
        };

        let reader = index
            .reader_builder()
            .reload_policy(ReloadPolicy::Manual)
            .try_into()?;

        let writer = index.writer(HEAP_SIZE)?;

        Ok(PropertyIndex {
            index,
            reader,
            writer: Arc::new(RwLock::new(writer)),
            schema,
            fields,
        })
    }

    fn build_schema() -> (Schema, IndexFields) {
        let mut schema_builder = Schema::builder();

        let text_indexing = TextFieldIndexing::default()
            .set_tokenizer("default")
            .set_index_option(IndexRecordOption::WithFreqsAndPositions);

        let text_options = TextOptions::default()
            .set_indexing_options(text_indexing)
            .set_stored();

        let fields = IndexFields {
            entity_type: schema_builder.add_text_field("entity_type", STRING | STORED),
            id: schema_builder.add_text_field("id", STRING | STORED),
            title: schema_builder.add_text_field("title", text_options.clone()),
            subtitle: schema_builder.add_text_field("subtitle", text_options.clone()),
            body: schema_builder.add_text_field("body", text_options),
            keywords: schema_builder.add_text_field("keywords", STRING | STORED),
            href: schema_builder.add_text_field("href", STRING | STORED),
            icon: schema_builder.add_text_field("icon", STRING | STORED),
        };

        (schema_builder.build(), fields)
    }

    /// Index documents for a property.
    ///
    /// This replaces all existing documents for the given entity types.
    pub fn index_documents(&self, property_id: &str, documents: Vec<Document>) -> Result<usize> {
        let property_index = self.get_or_create_index(property_id)?;
        let count = documents.len();

        let mut writer = property_index.writer.write();

        for doc in documents {
            let tantivy_doc = self.build_tantivy_doc(&property_index.fields, &doc);

            // Delete existing document with same ID
            let id_term = Term::from_field_text(property_index.fields.id, &doc.id);
            writer.delete_term(id_term);

            writer.add_document(tantivy_doc)?;
        }

        writer.commit()?;
        property_index.reader.reload()?;
        debug!(property_id, count, "Indexed documents");

        Ok(count)
    }

    /// Index a single document, replacing any existing document with the same ID.
    pub fn index_document(&self, property_id: &str, document: Document) -> Result<()> {
        self.index_documents(property_id, vec![document])?;
        Ok(())
    }

    /// Delete a document by ID.
    pub fn delete_document(&self, property_id: &str, document_id: &str) -> Result<()> {
        let property_index = self.get_or_create_index(property_id)?;
        let mut writer = property_index.writer.write();

        let id_term = Term::from_field_text(property_index.fields.id, document_id);
        writer.delete_term(id_term);
        writer.commit()?;
        property_index.reader.reload()?;

        debug!(property_id, document_id, "Deleted document");
        Ok(())
    }

    fn build_tantivy_doc(&self, fields: &IndexFields, doc: &Document) -> TantivyDocument {
        let mut tantivy_doc = TantivyDocument::new();

        tantivy_doc.add_text(fields.entity_type, &doc.entity_type);
        tantivy_doc.add_text(fields.id, &doc.id);
        tantivy_doc.add_text(fields.title, &doc.title);

        if let Some(subtitle) = &doc.subtitle {
            tantivy_doc.add_text(fields.subtitle, subtitle);
        }

        if let Some(body) = &doc.body {
            tantivy_doc.add_text(fields.body, body);
        }

        // Store keywords as JSON for retrieval
        let keywords_json = serde_json::to_string(&doc.keywords).unwrap_or_default();
        tantivy_doc.add_text(fields.keywords, &keywords_json);

        tantivy_doc.add_text(fields.href, &doc.href);
        tantivy_doc.add_text(fields.icon, &doc.icon);

        tantivy_doc
    }

    /// Search for documents matching the query.
    pub fn search(
        &self,
        property_id: &str,
        query: &str,
        limit: Option<usize>,
    ) -> Result<Vec<SearchHit>> {
        let property_index = self.get_or_create_index(property_id)?;
        let limit = limit.unwrap_or(self.config.default_limit);

        let searcher = property_index.reader.searcher();
        let query = self.build_query(&property_index.fields, query)?;

        let top_docs = searcher.search(&query, &TopDocs::with_limit(limit))?;

        let mut results = Vec::with_capacity(top_docs.len());
        for (score, doc_address) in top_docs {
            let retrieved_doc: TantivyDocument = searcher.doc(doc_address)?;
            if let Some(document) = self.extract_document(&property_index.fields, &retrieved_doc) {
                results.push(SearchHit::new(document, score));
            }
        }

        debug!(property_id, results = results.len(), "Search completed");
        Ok(results)
    }

    /// Search with entity type filter.
    pub fn search_typed(
        &self,
        property_id: &str,
        query: &str,
        entity_type: &str,
        limit: Option<usize>,
    ) -> Result<Vec<SearchHit>> {
        let property_index = self.get_or_create_index(property_id)?;
        let limit = limit.unwrap_or(self.config.default_limit);

        let searcher = property_index.reader.searcher();

        // Build text query
        let text_query = self.build_query(&property_index.fields, query)?;

        // Build type filter
        let type_term = Term::from_field_text(property_index.fields.entity_type, entity_type);
        let type_query = TermQuery::new(type_term, IndexRecordOption::Basic);

        // Combine with AND
        let combined = BooleanQuery::new(vec![
            (Occur::Must, Box::new(type_query) as Box<dyn Query>),
            (Occur::Must, text_query),
        ]);

        let top_docs = searcher.search(&combined, &TopDocs::with_limit(limit))?;

        let mut results = Vec::with_capacity(top_docs.len());
        for (score, doc_address) in top_docs {
            let retrieved_doc: TantivyDocument = searcher.doc(doc_address)?;
            if let Some(document) = self.extract_document(&property_index.fields, &retrieved_doc) {
                results.push(SearchHit::new(document, score));
            }
        }

        Ok(results)
    }

    fn build_query(&self, fields: &IndexFields, query_str: &str) -> Result<Box<dyn Query>> {
        let query_lower = query_str.to_lowercase();
        let mut subqueries: Vec<(Occur, Box<dyn Query>)> = Vec::new();

        // Search in title (highest weight)
        let title_term = Term::from_field_text(fields.title, &query_lower);
        let title_fuzzy = FuzzyTermQuery::new(title_term, self.config.fuzzy_distance, true);
        subqueries.push((Occur::Should, Box::new(title_fuzzy)));

        // Search in subtitle
        let subtitle_term = Term::from_field_text(fields.subtitle, &query_lower);
        let subtitle_fuzzy = FuzzyTermQuery::new(subtitle_term, self.config.fuzzy_distance, true);
        subqueries.push((Occur::Should, Box::new(subtitle_fuzzy)));

        // Search in body
        let body_term = Term::from_field_text(fields.body, &query_lower);
        let body_fuzzy = FuzzyTermQuery::new(body_term, self.config.fuzzy_distance, true);
        subqueries.push((Occur::Should, Box::new(body_fuzzy)));

        Ok(Box::new(BooleanQuery::new(subqueries)))
    }

    fn extract_document(&self, fields: &IndexFields, doc: &TantivyDocument) -> Option<Document> {
        let get_text = |field: Field| -> Option<String> {
            doc.get_first(field)
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        };

        let entity_type = get_text(fields.entity_type)?;
        let id = get_text(fields.id)?;
        let title = get_text(fields.title)?;
        let href = get_text(fields.href)?;
        let icon = get_text(fields.icon)?;

        let mut document = Document::new(entity_type, id, title, href, icon);
        document.subtitle = get_text(fields.subtitle);
        document.body = get_text(fields.body);

        // Parse keywords JSON back into HashMap
        if let Some(keywords_json) = get_text(fields.keywords) {
            if let Ok(keywords) = serde_json::from_str(&keywords_json) {
                document.keywords = keywords;
            }
        }

        Some(document)
    }

    /// Check if a property has an index.
    pub fn has_index(&self, property_id: &str) -> bool {
        self.indices.read().contains_key(property_id)
    }

    /// Get the number of documents in a property's index.
    pub fn document_count(&self, property_id: &str) -> Result<u64> {
        let property_index = self.get_or_create_index(property_id)?;
        let searcher = property_index.reader.searcher();
        Ok(searcher.num_docs())
    }

    /// Clear all documents from a property's index.
    pub fn clear_index(&self, property_id: &str) -> Result<()> {
        let property_index = self.get_or_create_index(property_id)?;
        let mut writer = property_index.writer.write();
        writer.delete_all_documents()?;
        writer.commit()?;
        property_index.reader.reload()?;
        info!(property_id, "Cleared index");
        Ok(())
    }

    /// Remove a property's index entirely.
    pub fn remove_index(&self, property_id: &str) -> Result<()> {
        let mut indices = self.indices.write();
        if indices.remove(property_id).is_some() {
            // If persistent, remove directory
            if let Some(base_dir) = &self.config.index_dir {
                let index_path = base_dir.join(property_id);
                if index_path.exists() {
                    std::fs::remove_dir_all(&index_path)?;
                }
            }
            info!(property_id, "Removed index");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_in_memory_index() {
        let engine = SearchEngine::in_memory();

        let docs = vec![
            Document::new("unit", "unit_1", "Apartment 101A", "/units/unit_1", "home"),
            Document::new("unit", "unit_2", "Suite 205B", "/units/unit_2", "home"),
            Document::new(
                "person",
                "person_1",
                "John Smith",
                "/persons/person_1",
                "user",
            ),
        ];

        engine.index_documents("prop_1", docs).unwrap();

        let results = engine.search("prop_1", "101a", None).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].document.title, "Apartment 101A");

        let results = engine.search("prop_1", "john", None).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].document.title, "John Smith");
    }

    #[test]
    fn test_typed_search() {
        let engine = SearchEngine::in_memory();

        let docs = vec![
            Document::new("unit", "unit_1", "John's Unit", "/units/unit_1", "home"),
            Document::new(
                "person",
                "person_1",
                "John Smith",
                "/persons/person_1",
                "user",
            ),
        ];

        engine.index_documents("prop_1", docs).unwrap();

        let results = engine
            .search_typed("prop_1", "john", "person", None)
            .unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].document.entity_type, "person");
    }

    #[test]
    fn test_document_update() {
        let engine = SearchEngine::in_memory();

        let doc1 = Document::new("unit", "unit_1", "Unit 101", "/units/unit_1", "home");
        engine.index_document("prop_1", doc1).unwrap();

        let doc2 = Document::new(
            "unit",
            "unit_1",
            "Unit 101 - Updated",
            "/units/unit_1",
            "home",
        );
        engine.index_document("prop_1", doc2).unwrap();

        let results = engine.search("prop_1", "updated", None).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].document.title, "Unit 101 - Updated");

        assert_eq!(engine.document_count("prop_1").unwrap(), 1);
    }

    #[test]
    fn test_delete_document() {
        let engine = SearchEngine::in_memory();

        let docs = vec![
            Document::new("unit", "unit_1", "Apartment Alpha", "/units/unit_1", "home"),
            Document::new("unit", "unit_2", "Suite Bravo", "/units/unit_2", "home"),
        ];

        engine.index_documents("prop_1", docs).unwrap();
        assert_eq!(engine.document_count("prop_1").unwrap(), 2);

        engine.delete_document("prop_1", "unit_1").unwrap();
        assert_eq!(engine.document_count("prop_1").unwrap(), 1);

        let results = engine.search("prop_1", "alpha", None).unwrap();
        assert_eq!(results.len(), 0);

        let results = engine.search("prop_1", "bravo", None).unwrap();
        assert_eq!(results.len(), 1);
    }
}
