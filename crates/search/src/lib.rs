//! Full-text search engine powered by Tantivy.
//!
//! This crate provides a high-performance search engine for any entity types.
//! It uses Tantivy for inverted index storage and BM25 scoring, with support
//! for fuzzy matching and real-time indexing.
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                        SearchEngine                             │
//! ├─────────────────────────────────────────────────────────────────┤
//! │  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────────┐ │
//! │  │   Schema    │  │    Index    │  │      QueryParser        │ │
//! │  │  (per-type) │  │  (Tantivy)  │  │  (fuzzy, prefix, exact) │ │
//! │  └─────────────┘  └─────────────┘  └─────────────────────────┘ │
//! │                                                                 │
//! │  Searchable trait → automatic schema + indexing                │
//! └─────────────────────────────────────────────────────────────────┘
//! ```
//!
//! ## Usage
//!
//! ```ignore
//! use search::{SearchEngine, Searchable, Document};
//!
//! // Create engine (in-memory for dev, persistent for prod)
//! let engine = SearchEngine::in_memory()?;
//!
//! // Index documents
//! engine.index("property_123", vec![
//!     Document::new("product", "prod_1", "Widget Pro", Some("Electronics")),
//!     Document::new("customer", "cust_1", "John Doe", Some("Premium")),
//! ])?;
//!
//! // Search
//! let results = engine.search("property_123", "widget", 10)?;
//! ```
//!
//! ## Implementing Searchable
//!
//! ```ignore
//! use search::{Searchable, SearchField, FieldType};
//!
//! pub struct Product {
//!     pub id: String,
//!     pub name: String,
//!     pub description: Option<String>,
//!     pub category: String,
//! }
//!
//! impl Searchable for Product {
//!     fn entity_type() -> &'static str { "product" }
//!     fn id(&self) -> &str { &self.id }
//!     fn primary_text(&self) -> &str { &self.name }
//!     fn secondary_text(&self) -> Option<&str> { self.description.as_deref() }
//!
//!     fn search_fields() -> Vec<SearchField> {
//!         vec![
//!             SearchField::new("name", FieldType::Text).boost(2.0),
//!             SearchField::new("description", FieldType::Text),
//!             SearchField::new("category", FieldType::Keyword),
//!         ]
//!     }
//! }
//! ```

mod engine;
mod error;
mod schema;
mod traits;

pub mod index;
pub mod query;

pub use engine::{SearchConfig, SearchEngine};
pub use error::{Result, SearchError};
pub use schema::{Document, SearchHit};
pub use traits::{FieldType, SearchField, Searchable};

/// Re-export tantivy types that users might need
pub use tantivy::Score;
