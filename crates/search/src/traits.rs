//! Searchable trait and field definitions.
//!
//! Entities implement `Searchable` to participate in full-text search.
//! The trait defines which fields to index and how to weight them.

use serde::{Deserialize, Serialize};

/// Field type for search indexing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldType {
    /// Primary searchable text (title, name) - highest weight
    Title,
    /// Secondary searchable text (description, notes) - medium weight
    Body,
    /// Exact match field (status, type) - for filtering
    Keyword,
    /// Stored but not indexed (for returning in results)
    Stored,
}

/// A field definition for a searchable entity.
#[derive(Debug, Clone)]
pub struct SearchField {
    pub name: &'static str,
    pub field_type: FieldType,
    pub boost: f32,
}

impl SearchField {
    pub const fn title(name: &'static str) -> Self {
        Self {
            name,
            field_type: FieldType::Title,
            boost: 2.0,
        }
    }

    pub const fn body(name: &'static str) -> Self {
        Self {
            name,
            field_type: FieldType::Body,
            boost: 1.0,
        }
    }

    pub const fn keyword(name: &'static str) -> Self {
        Self {
            name,
            field_type: FieldType::Keyword,
            boost: 1.0,
        }
    }

    pub const fn stored(name: &'static str) -> Self {
        Self {
            name,
            field_type: FieldType::Stored,
            boost: 0.0,
        }
    }

    pub const fn with_boost(mut self, boost: f32) -> Self {
        self.boost = boost;
        self
    }
}

/// Trait for entities that can be indexed and searched.
///
/// Implementors define their searchable fields and provide
/// methods to extract field values from instances.
pub trait Searchable: Send + Sync {
    /// Unique type identifier (e.g., "unit", "person", "vehicle")
    fn entity_type() -> &'static str;

    /// Define the searchable fields for this entity type
    fn search_fields() -> &'static [SearchField];

    /// Get the unique ID for this instance
    fn id(&self) -> &str;

    /// Get the value for a field by name
    fn field_value(&self, field_name: &str) -> Option<String>;

    /// Get the display title for search results
    fn title(&self) -> String;

    /// Get optional subtitle for search results
    fn subtitle(&self) -> Option<String> {
        None
    }

    /// Get the href/URL for this entity
    fn href(&self) -> String;

    /// Get the icon name for this entity type
    fn icon() -> &'static str;
}
