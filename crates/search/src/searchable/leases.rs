//! Searchable implementation for leases.

use crate::traits::{FieldType, Searchable, SearchField};

#[derive(Debug, Clone)]
pub struct SearchableLease {
    pub id: String,
    pub unit_label: String,
    pub primary_resident_name: Option<String>,
    pub status: String,
    pub lease_start: String,
    pub lease_end: String,
    pub monthly_rent: String,
    pub property_id: String,
}

impl SearchableLease {
    const FIELDS: &'static [SearchField] = &[
        SearchField {
            name: "unit",
            field_type: FieldType::Title,
            boost: 2.0,
        },
        SearchField {
            name: "resident",
            field_type: FieldType::Title,
            boost: 2.0,
        },
        SearchField {
            name: "dates",
            field_type: FieldType::Body,
            boost: 0.5,
        },
        SearchField {
            name: "status",
            field_type: FieldType::Keyword,
            boost: 1.0,
        },
    ];
}

impl Searchable for SearchableLease {
    fn entity_type() -> &'static str {
        "lease"
    }

    fn search_fields() -> &'static [SearchField] {
        Self::FIELDS
    }

    fn id(&self) -> &str {
        &self.id
    }

    fn field_value(&self, field_name: &str) -> Option<String> {
        match field_name {
            "unit" => Some(self.unit_label.clone()),
            "resident" => self.primary_resident_name.clone(),
            "dates" => Some(format!("{} to {}", self.lease_start, self.lease_end)),
            "status" => Some(self.status.clone()),
            _ => None,
        }
    }

    fn title(&self) -> String {
        match &self.primary_resident_name {
            Some(name) => format!("{} - Unit {}", name, self.unit_label),
            None => format!("Unit {}", self.unit_label),
        }
    }

    fn subtitle(&self) -> Option<String> {
        Some(format!("{} • {}/mo", format_status(&self.status), self.monthly_rent))
    }

    fn href(&self) -> String {
        format!("/leasing/leases/{}", self.id)
    }

    fn icon() -> &'static str {
        "file-text"
    }
}

fn format_status(status: &str) -> String {
    match status {
        "draft" => "Draft".to_string(),
        "sent" => "Sent".to_string(),
        "viewed" => "Viewed".to_string(),
        "pending_approval" => "Pending Approval".to_string(),
        "executed" => "Executed".to_string(),
        "expired" => "Expired".to_string(),
        "voided" => "Voided".to_string(),
        _ => status.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_searchable_lease() {
        let lease = SearchableLease {
            id: "lease-123".to_string(),
            unit_label: "101".to_string(),
            primary_resident_name: Some("John Smith".to_string()),
            status: "executed".to_string(),
            lease_start: "2024-01-01".to_string(),
            lease_end: "2025-01-01".to_string(),
            monthly_rent: "$1,500".to_string(),
            property_id: "prop-1".to_string(),
        };

        assert_eq!(SearchableLease::entity_type(), "lease");
        assert_eq!(lease.id(), "lease-123");
        assert_eq!(lease.title(), "John Smith - Unit 101");
        assert_eq!(lease.subtitle(), Some("Executed • $1,500/mo".to_string()));
        assert_eq!(lease.href(), "/leasing/leases/lease-123");
        assert_eq!(SearchableLease::icon(), "file-text");
    }

    #[test]
    fn test_lease_without_resident() {
        let lease = SearchableLease {
            id: "lease-456".to_string(),
            unit_label: "204".to_string(),
            primary_resident_name: None,
            status: "draft".to_string(),
            lease_start: "2024-02-01".to_string(),
            lease_end: "2025-02-01".to_string(),
            monthly_rent: "$2,000".to_string(),
            property_id: "prop-1".to_string(),
        };

        assert_eq!(lease.title(), "Unit 204");
        assert_eq!(lease.subtitle(), Some("Draft • $2,000/mo".to_string()));
    }

    #[test]
    fn test_field_values() {
        let lease = SearchableLease {
            id: "lease-789".to_string(),
            unit_label: "305".to_string(),
            primary_resident_name: Some("Jane Doe".to_string()),
            status: "pending_approval".to_string(),
            lease_start: "2024-03-01".to_string(),
            lease_end: "2025-03-01".to_string(),
            monthly_rent: "$1,800".to_string(),
            property_id: "prop-1".to_string(),
        };

        assert_eq!(lease.field_value("unit"), Some("305".to_string()));
        assert_eq!(lease.field_value("resident"), Some("Jane Doe".to_string()));
        assert_eq!(lease.field_value("status"), Some("pending_approval".to_string()));
    }
}
