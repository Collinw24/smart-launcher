//! Domain entity definitions.
//!
//! Modules declare what tables they own and how they relate to Core entities.
//!
//! Note: Types with `&'static str` fields only derive Serialize since they
//! are only sent to the frontend, never deserialized.

use serde::Serialize;

/// Core entities provided by the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CoreEntity {
    /// Organization (top-level tenant)
    Organization,
    /// Property (building/complex)
    Property,
    /// Unit (apartment/space)
    Unit,
    /// Person (resident, prospect, staff, vendor)
    Person,
    /// User (authentication identity)
    User,
}

/// Type of relationship between entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RelationType {
    /// This entity belongs to one parent
    BelongsTo,
    /// This entity has many children
    HasMany,
    /// Many-to-many through a join table
    ManyToMany,
}

/// Relationship to a Core entity.
#[derive(Debug, Clone, Serialize)]
pub struct CoreRelation {
    /// The Core entity this relates to
    pub entity: CoreEntity,
    /// The field name in this entity (e.g., "unit_id")
    pub field: &'static str,
    /// Type of relationship
    pub relation_type: RelationType,
}

/// Definition of a domain entity owned by a module.
#[derive(Debug, Clone, Serialize)]
pub struct EntityDefinition {
    /// Entity name (e.g., "Permit")
    pub name: &'static str,
    /// Database table name (e.g., "parking_permits")
    pub table: &'static str,
    /// Human-readable description
    pub description: &'static str,
    /// Relationships to Core entities
    pub core_relations: Vec<CoreRelation>,
}
