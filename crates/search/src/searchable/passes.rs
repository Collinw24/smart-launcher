//! Searchable implementation for parking passes.

use crate::traits::{FieldType, Searchable, SearchField};

#[derive(Debug, Clone)]
pub struct SearchablePass {
    pub id: String,
    pub pass_number: Option<String>,
    pub category: String,
    pub unit_label: Option<String>,
    pub owner_name: Option<String>,
    pub plate: Option<String>,
    pub status: String,
    pub property_id: String,
}

impl SearchablePass {
    const FIELDS: &'static [SearchField] = &[
        SearchField {
            name: "pass_number",
            field_type: FieldType::Title,
            boost: 2.5,
        },
        SearchField {
            name: "plate",
            field_type: FieldType::Title,
            boost: 2.0,
        },
        SearchField {
            name: "owner",
            field_type: FieldType::Body,
            boost: 1.5,
        },
        SearchField {
            name: "unit",
            field_type: FieldType::Body,
            boost: 1.5,
        },
        SearchField {
            name: "category",
            field_type: FieldType::Keyword,
            boost: 1.0,
        },
        SearchField {
            name: "status",
            field_type: FieldType::Keyword,
            boost: 1.0,
        },
    ];
}

impl Searchable for SearchablePass {
    fn entity_type() -> &'static str {
        "pass"
    }

    fn search_fields() -> &'static [SearchField] {
        Self::FIELDS
    }

    fn id(&self) -> &str {
        &self.id
    }

    fn field_value(&self, field_name: &str) -> Option<String> {
        match field_name {
            "pass_number" => self.pass_number.clone(),
            "plate" => self.plate.clone(),
            "owner" => self.owner_name.clone(),
            "unit" => self.unit_label.clone(),
            "category" => Some(self.category.clone()),
            "status" => Some(self.status.clone()),
            _ => None,
        }
    }

    fn title(&self) -> String {
        self.pass_number
            .clone()
            .or_else(|| self.plate.clone())
            .unwrap_or_else(|| format!("Pass {}", &self.id[..8.min(self.id.len())]))
    }

    fn subtitle(&self) -> Option<String> {
        let mut parts = Vec::new();
        if let Some(unit) = &self.unit_label {
            parts.push(format!("Unit {}", unit));
        }
        if let Some(owner) = &self.owner_name {
            parts.push(owner.clone());
        }
        if parts.is_empty() {
            Some(self.category.clone())
        } else {
            Some(parts.join(" - "))
        }
    }

    fn href(&self) -> String {
        format!("/parking/passes/{}", self.id)
    }

    fn icon() -> &'static str {
        "ticket"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_searchable_pass() {
        let pass = SearchablePass {
            id: "pass-123".to_string(),
            pass_number: Some("P-001".to_string()),
            category: "resident".to_string(),
            unit_label: Some("101".to_string()),
            owner_name: Some("John Smith".to_string()),
            plate: Some("ABC1234".to_string()),
            status: "active".to_string(),
            property_id: "prop-1".to_string(),
        };

        assert_eq!(SearchablePass::entity_type(), "pass");
        assert_eq!(pass.id(), "pass-123");
        assert_eq!(pass.title(), "P-001");
        assert_eq!(pass.subtitle(), Some("Unit 101 - John Smith".to_string()));
        assert_eq!(pass.href(), "/parking/passes/pass-123");
        assert_eq!(SearchablePass::icon(), "ticket");
    }

    #[test]
    fn test_title_fallbacks() {
        let pass_no_number = SearchablePass {
            id: "pass-456".to_string(),
            pass_number: None,
            category: "guest".to_string(),
            unit_label: None,
            owner_name: None,
            plate: Some("XYZ9999".to_string()),
            status: "active".to_string(),
            property_id: "prop-1".to_string(),
        };

        assert_eq!(pass_no_number.title(), "XYZ9999");

        let pass_minimal = SearchablePass {
            id: "pass-789abc".to_string(),
            pass_number: None,
            category: "guest".to_string(),
            unit_label: None,
            owner_name: None,
            plate: None,
            status: "active".to_string(),
            property_id: "prop-1".to_string(),
        };

        assert_eq!(pass_minimal.title(), "Pass pass-789");
        assert_eq!(pass_minimal.subtitle(), Some("guest".to_string()));
    }
}
