//! Error types for the search crate.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum SearchError {
    #[error("Index error: {0}")]
    Index(#[from] tantivy::TantivyError),

    #[error("Query parse error: {0}")]
    QueryParse(#[from] tantivy::query::QueryParserError),

    #[error("Schema error: {0}")]
    Schema(String),

    #[error("Document error: {0}")]
    Document(String),

    #[error("Property index not found: {0}")]
    PropertyNotFound(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, SearchError>;
