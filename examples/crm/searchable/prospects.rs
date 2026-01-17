//! Searchable implementation for leasing prospects.

use crate::traits::{FieldType, Searchable, SearchField};

#[derive(Debug, Clone)]
pub struct SearchableProspect {
    pub id: String,
    pub first_name: String,
    pub last_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub stage: String,
    pub source: Option<String>,
    pub assigned_to_name: Option<String>,
    pub property_id: String,
}

impl SearchableProspect {
    const FIELDS: &'static [SearchField] = &[
        SearchField {
            name: "name",
            field_type: FieldType::Title,
            boost: 2.0,
        },
        SearchField {
            name: "email",
            field_type: FieldType::Body,
            boost: 1.5,
        },
        SearchField {
            name: "phone",
            field_type: FieldType::Body,
            boost: 1.0,
        },
        SearchField {
            name: "assigned_to",
            field_type: FieldType::Body,
            boost: 0.8,
        },
        SearchField {
            name: "stage",
            field_type: FieldType::Keyword,
            boost: 1.0,
        },
        SearchField {
            name: "source",
            field_type: FieldType::Keyword,
            boost: 1.0,
        },
    ];

    pub fn full_name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
    }
}

impl Searchable for SearchableProspect {
    fn entity_type() -> &'static str {
        "prospect"
    }

    fn search_fields() -> &'static [SearchField] {
        Self::FIELDS
    }

    fn id(&self) -> &str {
        &self.id
    }

    fn field_value(&self, field_name: &str) -> Option<String> {
        match field_name {
            "name" => Some(self.full_name()),
            "email" => self.email.clone(),
            "phone" => self.phone.clone(),
            "assigned_to" => self.assigned_to_name.clone(),
            "stage" => Some(self.stage.clone()),
            "source" => self.source.clone(),
            _ => None,
        }
    }

    fn title(&self) -> String {
        self.full_name()
    }

    fn subtitle(&self) -> Option<String> {
        Some(format_stage(&self.stage))
    }

    fn href(&self) -> String {
        format!("/leasing/prospects/{}", self.id)
    }

    fn icon() -> &'static str {
        "user-plus"
    }
}

fn format_stage(stage: &str) -> String {
    match stage {
        "lead" => "Lead".to_string(),
        "contacted" => "Contacted".to_string(),
        "tour_scheduled" => "Tour Scheduled".to_string(),
        "tour_complete" => "Tour Complete".to_string(),
        "application" => "Application".to_string(),
        "approved" => "Approved".to_string(),
        "lease_sent" => "Lease Sent".to_string(),
        "signed" => "Signed".to_string(),
        "moved_in" => "Moved In".to_string(),
        "lost" => "Lost".to_string(),
        _ => stage.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_searchable_prospect() {
        let prospect = SearchableProspect {
            id: "prospect-123".to_string(),
            first_name: "John".to_string(),
            last_name: "Smith".to_string(),
            email: Some("john@example.com".to_string()),
            phone: Some("555-1234".to_string()),
            stage: "tour_scheduled".to_string(),
            source: Some("website".to_string()),
            assigned_to_name: Some("Jane Agent".to_string()),
            property_id: "prop-1".to_string(),
        };

        assert_eq!(SearchableProspect::entity_type(), "prospect");
        assert_eq!(prospect.id(), "prospect-123");
        assert_eq!(prospect.title(), "John Smith");
        assert_eq!(prospect.subtitle(), Some("Tour Scheduled".to_string()));
        assert_eq!(prospect.href(), "/leasing/prospects/prospect-123");
        assert_eq!(SearchableProspect::icon(), "user-plus");
    }

    #[test]
    fn test_field_values() {
        let prospect = SearchableProspect {
            id: "prospect-456".to_string(),
            first_name: "Jane".to_string(),
            last_name: "Doe".to_string(),
            email: None,
            phone: None,
            stage: "lead".to_string(),
            source: None,
            assigned_to_name: None,
            property_id: "prop-1".to_string(),
        };

        assert_eq!(prospect.field_value("name"), Some("Jane Doe".to_string()));
        assert_eq!(prospect.field_value("email"), None);
        assert_eq!(prospect.field_value("stage"), Some("lead".to_string()));
        assert_eq!(prospect.subtitle(), Some("Lead".to_string()));
    }
}
