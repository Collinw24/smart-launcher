//! Searchable implementation for units.
//!
//! Allows units to be indexed by the Tantivy search engine using the `Searchable` trait.

use crate::traits::{FieldType, Searchable, SearchField};

/// A unit entity that implements Searchable.
///
/// This struct wraps unit data from the database and implements the Searchable
/// trait, allowing it to be indexed by Tantivy.
#[derive(Debug, Clone)]
pub struct SearchableUnit {
    pub id: String,
    pub label: String,
    pub status: Option<String>,
    pub building_name: Option<String>,
    pub resident_names: Option<String>,
    pub property_id: String,
}

impl SearchableUnit {
    /// Search fields for unit indexing.
    const FIELDS: &'static [SearchField] = &[
        SearchField {
            name: "label",
            field_type: FieldType::Title,
            boost: 2.0,
        },
        SearchField {
            name: "building",
            field_type: FieldType::Body,
            boost: 1.5,
        },
        SearchField {
            name: "residents",
            field_type: FieldType::Body,
            boost: 1.0,
        },
        SearchField {
            name: "status",
            field_type: FieldType::Keyword,
            boost: 1.0,
        },
    ];
}

impl Searchable for SearchableUnit {
    fn entity_type() -> &'static str {
        "unit"
    }

    fn search_fields() -> &'static [SearchField] {
        Self::FIELDS
    }

    fn id(&self) -> &str {
        &self.id
    }

    fn field_value(&self, field_name: &str) -> Option<String> {
        match field_name {
            "label" => Some(self.label.clone()),
            "building" => self.building_name.clone(),
            "residents" => self.resident_names.clone(),
            "status" => self.status.clone(),
            _ => None,
        }
    }

    fn title(&self) -> String {
        self.label.clone()
    }

    fn subtitle(&self) -> Option<String> {
        self.building_name.clone()
    }

    fn href(&self) -> String {
        format!("/units/{}", self.id)
    }

    fn icon() -> &'static str {
        "home"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_searchable_unit_fields() {
        let unit = SearchableUnit {
            id: "unit-123".to_string(),
            label: "101".to_string(),
            status: Some("occupied".to_string()),
            building_name: Some("Building A".to_string()),
            resident_names: Some("John Smith".to_string()),
            property_id: "prop-1".to_string(),
        };

        assert_eq!(SearchableUnit::entity_type(), "unit");
        assert_eq!(unit.id(), "unit-123");
        assert_eq!(unit.title(), "101");
        assert_eq!(unit.subtitle(), Some("Building A".to_string()));
        assert_eq!(unit.href(), "/units/unit-123");
        assert_eq!(SearchableUnit::icon(), "home");
    }

    #[test]
    fn test_field_values() {
        let unit = SearchableUnit {
            id: "unit-456".to_string(),
            label: "204".to_string(),
            status: Some("vacant".to_string()),
            building_name: None,
            resident_names: None,
            property_id: "prop-1".to_string(),
        };

        assert_eq!(unit.field_value("label"), Some("204".to_string()));
        assert_eq!(unit.field_value("status"), Some("vacant".to_string()));
        assert_eq!(unit.field_value("building"), None);
        assert_eq!(unit.field_value("residents"), None);
        assert_eq!(unit.field_value("unknown"), None);
    }

    #[test]
    fn test_search_fields_defined() {
        let fields = SearchableUnit::search_fields();
        assert!(!fields.is_empty());

        let label_field = fields.iter().find(|f| f.name == "label");
        assert!(label_field.is_some());
        assert_eq!(label_field.unwrap().field_type, FieldType::Title);
    }
}
