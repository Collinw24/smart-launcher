//! Capability-based permission gating for launcher actions.
//!
//! Maps grammar action strings (e.g., "/note", "/tow") to backend capabilities
//! and checks if the user's role has permission. If not, the action is silently
//! downgraded to a search—users never learn about actions they can't perform.

use crate::search::EntityType;

/// Backend capabilities that can be triggered via launcher actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Capability {
    CreateNote,
    IssuePass,
    IssueGuestPass,
    RequestTow,
    ViewLedger,
    EditUnit,
    EditPerson,
    EditVehicle,
    ArchiveEntity,
    CallPerson,
}

impl Capability {
    /// Map a grammar action string + entity type to a capability.
    /// Returns None if the action is not recognized or not applicable.
    pub fn from_action(action: &str, entity_type: EntityType) -> Option<Self> {
        let action_lower = action.to_lowercase();
        match (action_lower.as_str(), entity_type) {
            // Notes can be added to anything
            ("note", _) => Some(Self::CreateNote),
            ("comment", _) => Some(Self::CreateNote),

            // Pass actions
            ("pass", EntityType::Vehicle) => Some(Self::IssuePass),
            ("pass", EntityType::Unit) => Some(Self::IssuePass),
            ("guest", EntityType::Unit) => Some(Self::IssueGuestPass),
            ("guestpass", EntityType::Unit) => Some(Self::IssueGuestPass),

            // Enforcement actions
            ("tow", EntityType::Vehicle) => Some(Self::RequestTow),
            ("boot", EntityType::Vehicle) => Some(Self::RequestTow),

            // Financial
            ("ledger", EntityType::Person) => Some(Self::ViewLedger),
            ("ledger", EntityType::Unit) => Some(Self::ViewLedger),
            ("charges", EntityType::Unit) => Some(Self::ViewLedger),

            // Edit actions
            ("edit", EntityType::Unit) => Some(Self::EditUnit),
            ("edit", EntityType::Person) => Some(Self::EditPerson),
            ("edit", EntityType::Vehicle) => Some(Self::EditVehicle),

            // Archive/deactivate
            ("archive", _) => Some(Self::ArchiveEntity),
            ("deactivate", _) => Some(Self::ArchiveEntity),

            // Communication
            ("call", EntityType::Person) => Some(Self::CallPerson),
            ("phone", EntityType::Person) => Some(Self::CallPerson),

            _ => None,
        }
    }

    /// Get the permission key required for this capability.
    pub fn required_permission(&self) -> &'static str {
        match self {
            Self::CreateNote => "notes:create",
            Self::IssuePass => "parking:pass:create",
            Self::IssueGuestPass => "parking:guest_pass:create",
            Self::RequestTow => "parking:enforcement:tow",
            Self::ViewLedger => "billing:ledger:read",
            Self::EditUnit => "units:update",
            Self::EditPerson => "people:update",
            Self::EditVehicle => "parking:vehicle:update",
            Self::ArchiveEntity => "entities:archive",
            Self::CallPerson => "people:read",
        }
    }
}

/// Check if a user has a specific capability based on their permissions.
pub fn user_has_capability(capability: Capability, user_permissions: &[String]) -> bool {
    let required = capability.required_permission();
    user_permissions.iter().any(|p| p == required || p == "*")
}

/// Check if an action is allowed for a user given the entity type.
/// Returns the capability if allowed, None if denied or unrecognized.
pub fn check_action_permission(
    action: &str,
    entity_type: EntityType,
    user_permissions: &[String],
) -> Option<Capability> {
    let capability = Capability::from_action(action, entity_type)?;

    if user_has_capability(capability, user_permissions) {
        Some(capability)
    } else {
        tracing::debug!(
            action = %action,
            entity_type = ?entity_type,
            required_permission = %capability.required_permission(),
            "Action denied: user lacks capability"
        );
        None
    }
}

/// Get default permissions for a role.
pub fn default_permissions_for_role(role: &str) -> Vec<String> {
    match role.to_lowercase().as_str() {
        "super_admin" | "superadmin" => vec![
            "notes:create".to_string(),
            "parking:pass:create".to_string(),
            "parking:guest_pass:create".to_string(),
            "parking:enforcement:tow".to_string(),
            "billing:ledger:read".to_string(),
            "units:update".to_string(),
            "people:update".to_string(),
            "parking:vehicle:update".to_string(),
            "entities:archive".to_string(),
            "people:read".to_string(),
        ],
        "property_admin" => vec![
            "notes:create".to_string(),
            "parking:pass:create".to_string(),
            "parking:guest_pass:create".to_string(),
            "billing:ledger:read".to_string(),
            "units:update".to_string(),
            "people:update".to_string(),
            "parking:vehicle:update".to_string(),
            "people:read".to_string(),
        ],
        "enforcement" | "enforcement_officer" => vec![
            "notes:create".to_string(),
            "parking:guest_pass:create".to_string(),
            "parking:enforcement:tow".to_string(),
            "parking:vehicle:update".to_string(),
        ],
        "leasing" | "leasing_agent" => vec![
            "notes:create".to_string(),
            "parking:guest_pass:create".to_string(),
            "people:update".to_string(),
            "people:read".to_string(),
        ],
        "maintenance" | "maintenance_tech" => vec![
            "notes:create".to_string(),
            "units:update".to_string(),
        ],
        _ => vec![
            "notes:create".to_string(),
            "people:read".to_string(),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_capability_from_action() {
        assert_eq!(
            Capability::from_action("note", EntityType::Unit),
            Some(Capability::CreateNote)
        );
        assert_eq!(
            Capability::from_action("tow", EntityType::Vehicle),
            Some(Capability::RequestTow)
        );
        assert_eq!(
            Capability::from_action("tow", EntityType::Person),
            None // Tow doesn't apply to persons
        );
    }

    #[test]
    fn test_user_has_capability() {
        let perms = vec!["notes:create".to_string(), "parking:pass:create".to_string()];

        assert!(user_has_capability(Capability::CreateNote, &perms));
        assert!(user_has_capability(Capability::IssuePass, &perms));
        assert!(!user_has_capability(Capability::RequestTow, &perms));
    }

    #[test]
    fn test_wildcard_permission() {
        let perms = vec!["*".to_string()];
        assert!(user_has_capability(Capability::RequestTow, &perms));
    }

    #[test]
    fn test_check_action_permission() {
        let perms = vec!["notes:create".to_string()];

        // Allowed
        assert!(check_action_permission("note", EntityType::Unit, &perms).is_some());

        // Denied (no tow permission)
        assert!(check_action_permission("tow", EntityType::Vehicle, &perms).is_none());

        // Unknown action
        assert!(check_action_permission("xyzzy", EntityType::Unit, &perms).is_none());
    }

    #[test]
    fn test_enforcement_role_permissions() {
        let perms = default_permissions_for_role("enforcement");

        // Enforcement can tow
        assert!(check_action_permission("tow", EntityType::Vehicle, &perms).is_some());
        // Enforcement can add notes
        assert!(check_action_permission("note", EntityType::Vehicle, &perms).is_some());
        // Enforcement cannot view ledger
        assert!(check_action_permission("ledger", EntityType::Person, &perms).is_none());
    }

    #[test]
    fn test_leasing_role_permissions() {
        let perms = default_permissions_for_role("leasing");

        // Leasing cannot tow
        assert!(check_action_permission("tow", EntityType::Vehicle, &perms).is_none());
        // Leasing can add notes
        assert!(check_action_permission("note", EntityType::Unit, &perms).is_some());
        // Leasing can call people
        assert!(check_action_permission("call", EntityType::Person, &perms).is_some());
    }
}
