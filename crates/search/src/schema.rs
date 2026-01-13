//! Document schema for search indexing.
//!
//! Documents are the unit of indexing in Tantivy. This module provides
//! a simplified Document type that can be converted to Tantivy documents.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A document to be indexed.
///
/// This is a simplified representation that gets converted to a Tantivy document
/// during indexing. It contains all the fields needed for search and display.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Document {
    /// Entity type (e.g., "unit", "person")
    pub entity_type: String,
    /// Unique entity ID
    pub id: String,
    /// Primary searchable text (name, label)
    pub title: String,
    /// Secondary searchable text
    pub subtitle: Option<String>,
    /// Additional searchable content
    pub body: Option<String>,
    /// Keyword fields for filtering (status, type, etc.)
    pub keywords: HashMap<String, String>,
    /// The href/URL path for this entity
    pub href: String,
    /// Icon name for display
    pub icon: String,
}

impl Document {
    /// Create a new document with required fields.
    pub fn new(
        entity_type: impl Into<String>,
        id: impl Into<String>,
        title: impl Into<String>,
        href: impl Into<String>,
        icon: impl Into<String>,
    ) -> Self {
        Self {
            entity_type: entity_type.into(),
            id: id.into(),
            title: title.into(),
            subtitle: None,
            body: None,
            keywords: HashMap::new(),
            href: href.into(),
            icon: icon.into(),
        }
    }

    /// Add a subtitle.
    pub fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Add body text for additional searchable content.
    pub fn with_body(mut self, body: impl Into<String>) -> Self {
        self.body = Some(body.into());
        self
    }

    /// Add a keyword field for filtering.
    pub fn with_keyword(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.keywords.insert(key.into(), value.into());
        self
    }

    /// Create from a Searchable entity.
    pub fn from_searchable<T: crate::Searchable>(entity: &T) -> Self {
        let mut doc = Self::new(
            T::entity_type(),
            entity.id(),
            entity.title(),
            entity.href(),
            T::icon(),
        );

        if let Some(subtitle) = entity.subtitle() {
            doc.subtitle = Some(subtitle);
        }

        let mut body_parts = Vec::new();

        // Extract field values
        for field in T::search_fields() {
            if let Some(value) = entity.field_value(field.name) {
                match field.field_type {
                    crate::FieldType::Keyword => {
                        doc.keywords.insert(field.name.to_string(), value);
                    }
                    crate::FieldType::Body => {
                        body_parts.push(value);
                    }
                    _ => {}
                }
            }
        }

        if !body_parts.is_empty() {
            doc.body = Some(body_parts.join(" "));
        }

        doc
    }
}

/// A search result returned from queries.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    /// The matched document
    pub document: Document,
    /// Tantivy relevance score
    pub score: f32,
    /// Which fields matched (for highlighting)
    pub matched_fields: Vec<String>,
}

impl SearchHit {
    pub fn new(document: Document, score: f32) -> Self {
        Self {
            document,
            score,
            matched_fields: vec![],
        }
    }

    pub fn with_matched_fields(mut self, fields: Vec<String>) -> Self {
        self.matched_fields = fields;
        self
    }
}
