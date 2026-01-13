//! Permission definitions and role defaults.
//!
//! Modules define what actions users can take and which roles get those permissions.
//!
//! Note: These types only derive Serialize since they contain `&'static str` fields
//! and are only sent to the frontend, never deserialized.

use serde::Serialize;

/// A permission that controls access to a module feature.
#[derive(Debug, Clone, Serialize)]
pub struct Permission {
    /// Unique key using dot notation (e.g., "parking.permits.create")
    pub key: &'static str,
    /// Human-readable description
    pub description: &'static str,
    /// Grouping for UI display (e.g., "Permits", "Vehicles")
    pub group: &'static str,
}

/// Default permissions for each role.
///
/// Wildcards are supported: `parking.*`, `parking.permits.*`
#[derive(Debug, Clone, Default, Serialize)]
pub struct RoleDefaults {
    /// Organization administrator (full access)
    pub org_admin: Vec<&'static str>,
    /// Property administrator
    pub property_admin: Vec<&'static str>,
    /// Property staff member
    pub property_staff: Vec<&'static str>,
    /// Enforcement officer
    pub enforcement: Vec<&'static str>,
    /// Resident (scoped to their own data)
    pub resident: Vec<&'static str>,
}

impl RoleDefaults {
    /// Create a new RoleDefaults with all roles having the same permissions.
    pub fn all(permissions: Vec<&'static str>) -> Self {
        Self {
            org_admin: permissions.clone(),
            property_admin: permissions.clone(),
            property_staff: permissions.clone(),
            enforcement: permissions.clone(),
            resident: permissions,
        }
    }
}
