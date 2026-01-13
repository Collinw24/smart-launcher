//! Searchable implementation for persons (residents, prospects, staff).

use crate::traits::{FieldType, Searchable, SearchField};

#[derive(Debug, Clone)]
pub struct SearchablePerson {
    pub id: String,
    pub name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub person_type: String,
    pub unit_label: Option<String>,
    pub status: Option<String>,
    pub property_id: String,
}

impl SearchablePerson {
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
            name: "unit",
            field_type: FieldType::Body,
            boost: 1.5,
        },
        SearchField {
            name: "person_type",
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

impl Searchable for SearchablePerson {
    fn entity_type() -> &'static str {
        "person"
    }

    fn search_fields() -> &'static [SearchField] {
        Self::FIELDS
    }

    fn id(&self) -> &str {
        &self.id
    }

    fn field_value(&self, field_name: &str) -> Option<String> {
        match field_name {
            "name" => Some(self.name.clone()),
            "email" => self.email.clone(),
            "phone" => self.phone.clone(),
            "unit" => self.unit_label.clone(),
            "person_type" => Some(self.person_type.clone()),
            "status" => self.status.clone(),
            _ => None,
        }
    }

    fn title(&self) -> String {
        self.name.clone()
    }

    fn subtitle(&self) -> Option<String> {
        match (&self.unit_label, &self.person_type) {
            (Some(unit), _) => Some(format!("Unit {}", unit)),
            (None, person_type) => Some(person_type.clone()),
        }
    }

    fn href(&self) -> String {
        format!("/people/{}", self.id)
    }

    fn icon() -> &'static str {
        "user"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_searchable_person() {
        let person = SearchablePerson {
            id: "person-123".to_string(),
            name: "John Smith".to_string(),
            email: Some("john@example.com".to_string()),
            phone: Some("555-1234".to_string()),
            person_type: "resident".to_string(),
            unit_label: Some("101".to_string()),
            status: Some("current".to_string()),
            property_id: "prop-1".to_string(),
        };

        assert_eq!(SearchablePerson::entity_type(), "person");
        assert_eq!(person.id(), "person-123");
        assert_eq!(person.title(), "John Smith");
        assert_eq!(person.subtitle(), Some("Unit 101".to_string()));
        assert_eq!(person.href(), "/people/person-123");
        assert_eq!(SearchablePerson::icon(), "user");
    }

    #[test]
    fn test_field_values() {
        let person = SearchablePerson {
            id: "person-456".to_string(),
            name: "Jane Doe".to_string(),
            email: None,
            phone: None,
            person_type: "prospect".to_string(),
            unit_label: None,
            status: Some("pending".to_string()),
            property_id: "prop-1".to_string(),
        };

        assert_eq!(person.field_value("name"), Some("Jane Doe".to_string()));
        assert_eq!(person.field_value("email"), None);
        assert_eq!(person.field_value("person_type"), Some("prospect".to_string()));
        assert_eq!(person.subtitle(), Some("prospect".to_string()));
    }
}
