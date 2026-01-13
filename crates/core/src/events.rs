//! Domain event definitions.
//!
//! Modules define events for automation, timeline, audit, and analytics.
//!
//! Note: Definition types with `&'static str` fields only derive Serialize.

use serde::{Deserialize, Serialize};

/// Field in an event payload.
#[derive(Debug, Clone, Serialize)]
pub struct PayloadField {
    /// Field name
    pub name: &'static str,
    /// Field type (uuid, string, boolean, datetime, number)
    pub field_type: &'static str,
    /// Human-readable description
    pub description: &'static str,
}

/// Definition of a domain event.
#[derive(Debug, Clone, Serialize)]
pub struct EventDefinition {
    /// Event key (e.g., "parking.permit.created")
    pub key: &'static str,
    /// Human-readable description
    pub description: &'static str,
    /// Fields in the event payload
    pub payload: Vec<PayloadField>,
    /// Optional message template for activity timeline
    /// Supports mustache-style placeholders: "Guest pass issued for {{plate}}"
    pub timeline_message: Option<&'static str>,
}

/// An emitted event instance (uses owned strings for serialization round-trips).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainEvent {
    /// Event key
    pub key: String,
    /// Event payload as JSON
    pub payload: serde_json::Value,
    /// Property ID for multi-tenancy
    pub property_id: uuid::Uuid,
    /// User who triggered the event (if any)
    pub user_id: Option<uuid::Uuid>,
    /// Timestamp
    pub timestamp: chrono::DateTime<chrono::Utc>,
}

impl DomainEvent {
    /// Create a new domain event.
    pub fn new(
        key: impl Into<String>,
        payload: serde_json::Value,
        property_id: uuid::Uuid,
        user_id: Option<uuid::Uuid>,
    ) -> Self {
        Self {
            key: key.into(),
            payload,
            property_id,
            user_id,
            timestamp: chrono::Utc::now(),
        }
    }
}
