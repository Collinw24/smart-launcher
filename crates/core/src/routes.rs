//! UI route definitions.
//!
//! Modules define their frontend routes. The frontend renders these automatically.
//!
//! Note: Definition types with `&'static str` fields only derive Serialize.

use serde::Serialize;

/// Which portal a route belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Portal {
    /// Staff/admin portal
    Staff,
    /// Resident portal
    Resident,
    /// Both portals
    Both,
}

/// Definition of a frontend route.
#[derive(Debug, Clone, Serialize)]
pub struct RouteDefinition {
    /// URL path (e.g., "/parking/permits")
    pub path: &'static str,
    /// Display name
    pub name: &'static str,
    /// Required permission to view this route
    pub permission: &'static str,
    /// Which portal this route appears in
    pub portal: Portal,
    /// Optional icon name (lucide icon)
    pub icon: Option<&'static str>,
}
