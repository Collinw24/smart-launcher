//! Full-text search engine powered by Tantivy.
//!
//! This crate provides a high-performance search engine for the CRM entities.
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
//!     Document::new("unit", "unit_1", "Unit 101", Some("Building A")),
//!     Document::new("person", "person_1", "John Doe", Some("Resident")),
//! ])?;
//!
//! // Search
//! let results = engine.search("property_123", "john", 10)?;
//! ```

mod error;
mod traits;
mod engine;
mod schema;

pub mod index;
pub mod query;
pub mod searchable;

pub use error::{SearchError, Result};
pub use traits::{Searchable, SearchField, FieldType};
pub use engine::{SearchEngine, SearchConfig};
pub use schema::{Document, SearchHit};
pub use searchable::{SearchableUnit, SearchablePerson, SearchableVehicle, SearchablePass, SearchableProspect, SearchableLease};

/// Re-export tantivy types that users might need
pub use tantivy::Score;
