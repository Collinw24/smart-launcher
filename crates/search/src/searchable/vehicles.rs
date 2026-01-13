//! Searchable implementation for vehicles.

use crate::traits::{FieldType, Searchable, SearchField};

#[derive(Debug, Clone)]
pub struct SearchableVehicle {
    pub id: String,
    pub plate: String,
    pub make: Option<String>,
    pub model: Option<String>,
    pub color: Option<String>,
    pub owner_name: Option<String>,
    pub unit_label: Option<String>,
    pub status: String,
    pub property_id: String,
}

impl SearchableVehicle {
    const FIELDS: &'static [SearchField] = &[
        SearchField {
            name: "plate",
            field_type: FieldType::Title,
            boost: 3.0,
        },
        SearchField {
            name: "make",
            field_type: FieldType::Body,
            boost: 1.0,
        },
        SearchField {
            name: "model",
            field_type: FieldType::Body,
            boost: 1.0,
        },
        SearchField {
            name: "color",
            field_type: FieldType::Body,
            boost: 0.8,
        },
        SearchField {
            name: "owner",
            field_type: FieldType::Body,
            boost: 1.5,
        },
        SearchField {
            name: "unit",
            field_type: FieldType::Body,
            boost: 1.2,
        },
        SearchField {
            name: "status",
            field_type: FieldType::Keyword,
            boost: 1.0,
        },
    ];
}

impl Searchable for SearchableVehicle {
    fn entity_type() -> &'static str {
        "vehicle"
    }

    fn search_fields() -> &'static [SearchField] {
        Self::FIELDS
    }

    fn id(&self) -> &str {
        &self.id
    }

    fn field_value(&self, field_name: &str) -> Option<String> {
        match field_name {
            "plate" => Some(self.plate.clone()),
            "make" => self.make.clone(),
            "model" => self.model.clone(),
            "color" => self.color.clone(),
            "owner" => self.owner_name.clone(),
            "unit" => self.unit_label.clone(),
            "status" => Some(self.status.clone()),
            _ => None,
        }
    }

    fn title(&self) -> String {
        self.plate.clone()
    }

    fn subtitle(&self) -> Option<String> {
        let mut parts = Vec::new();
        if let (Some(make), Some(model)) = (&self.make, &self.model) {
            parts.push(format!("{} {}", make, model));
        } else if let Some(make) = &self.make {
            parts.push(make.clone());
        }
        if let Some(owner) = &self.owner_name {
            parts.push(owner.clone());
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" - "))
        }
    }

    fn href(&self) -> String {
        format!("/parking/vehicles/{}", self.id)
    }

    fn icon() -> &'static str {
        "car"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_searchable_vehicle() {
        let vehicle = SearchableVehicle {
            id: "vehicle-123".to_string(),
            plate: "ABC1234".to_string(),
            make: Some("Toyota".to_string()),
            model: Some("Camry".to_string()),
            color: Some("Silver".to_string()),
            owner_name: Some("John Smith".to_string()),
            unit_label: Some("101".to_string()),
            status: "active".to_string(),
            property_id: "prop-1".to_string(),
        };

        assert_eq!(SearchableVehicle::entity_type(), "vehicle");
        assert_eq!(vehicle.id(), "vehicle-123");
        assert_eq!(vehicle.title(), "ABC1234");
        assert_eq!(vehicle.subtitle(), Some("Toyota Camry - John Smith".to_string()));
        assert_eq!(vehicle.href(), "/parking/vehicles/vehicle-123");
        assert_eq!(SearchableVehicle::icon(), "car");
    }

    #[test]
    fn test_field_values() {
        let vehicle = SearchableVehicle {
            id: "vehicle-456".to_string(),
            plate: "XYZ9999".to_string(),
            make: None,
            model: None,
            color: None,
            owner_name: None,
            unit_label: None,
            status: "inactive".to_string(),
            property_id: "prop-1".to_string(),
        };

        assert_eq!(vehicle.field_value("plate"), Some("XYZ9999".to_string()));
        assert_eq!(vehicle.field_value("make"), None);
        assert_eq!(vehicle.field_value("status"), Some("inactive".to_string()));
        assert_eq!(vehicle.subtitle(), None);
    }
}
