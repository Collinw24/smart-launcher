//! Capability-based permission gating for launcher actions.
//!
//! Maps grammar action strings (e.g., "/note", "/edit") to backend capabilities
//! and checks if the user's role has permission. If not, the action is silently
//! downgraded to a search—users never learn about actions they can't perform.

/// Backend capabilities that can be triggered via launcher actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Capability {
    CreateNote,
    EditEntity,
    DeleteEntity,
    ViewDetails,
    Export,
    Import,
}

impl Capability {
    /// Map a grammar action string + entity type to a capability.
    /// Returns None if the action is not recognized or not applicable.
    pub fn from_action(action: &str, entity_type: &str) -> Option<Self> {
        let action_lower = action.to_lowercase();
        match action_lower.as_str() {
            "note" | "comment" => Some(Self::CreateNote),
            "edit" | "update" | "modify" => Some(Self::EditEntity),
            "delete" | "remove" | "archive" => Some(Self::DeleteEntity),
            "view" | "details" | "show" => Some(Self::ViewDetails),
            "export" | "download" => Some(Self::Export),
            "import" | "upload" => Some(Self::Import),
            _ => None,
        }
    }

    /// Get the permission key required for this capability.
    pub fn required_permission(&self) -> &'static str {
        match self {
            Self::CreateNote => "notes:create",
            Self::EditEntity => "entities:update",
            Self::DeleteEntity => "entities:delete",
            Self::ViewDetails => "entities:read",
            Self::Export => "data:export",
            Self::Import => "data:import",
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
    entity_type: &str,
    user_permissions: &[String],
) -> Option<Capability> {
    let capability = Capability::from_action(action, entity_type)?;

    if user_has_capability(capability, user_permissions) {
        Some(capability)
    } else {
        tracing::debug!(
            action = %action,
            entity_type = %entity_type,
            required_permission = %capability.required_permission(),
            "Action denied: user lacks capability"
        );
        None
    }
}

/// Get default permissions for a role.
pub fn default_permissions_for_role(role: &str) -> Vec<String> {
    match role.to_lowercase().as_str() {
        "super_admin" | "superadmin" | "admin" => vec![
            "notes:create".to_string(),
            "entities:update".to_string(),
            "entities:delete".to_string(),
            "entities:read".to_string(),
            "data:export".to_string(),
            "data:import".to_string(),
        ],
        "editor" | "manager" => vec![
            "notes:create".to_string(),
            "entities:update".to_string(),
            "entities:read".to_string(),
            "data:export".to_string(),
        ],
        "viewer" | "reader" => vec!["entities:read".to_string(), "data:export".to_string()],
        _ => vec!["entities:read".to_string()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_capability_from_action() {
        assert_eq!(
            Capability::from_action("note", "unit"),
            Some(Capability::CreateNote)
        );
        assert_eq!(
            Capability::from_action("edit", "product"),
            Some(Capability::EditEntity)
        );
        assert_eq!(Capability::from_action("xyz", "person"), None);
    }

    #[test]
    fn test_user_has_capability() {
        let perms = vec!["notes:create".to_string(), "entities:update".to_string()];

        assert!(user_has_capability(Capability::CreateNote, &perms));
        assert!(user_has_capability(Capability::EditEntity, &perms));
        assert!(!user_has_capability(Capability::DeleteEntity, &perms));
    }

    #[test]
    fn test_wildcard_permission() {
        let perms = vec!["*".to_string()];
        assert!(user_has_capability(Capability::DeleteEntity, &perms));
    }

    #[test]
    fn test_check_action_permission() {
        let perms = vec!["notes:create".to_string()];

        // Allowed
        assert!(check_action_permission("note", "unit", &perms).is_some());

        // Denied (no delete permission)
        assert!(check_action_permission("delete", "product", &perms).is_none());

        // Unknown action
        assert!(check_action_permission("xyzzy", "unit", &perms).is_none());
    }

    #[test]
    fn test_admin_role_permissions() {
        let perms = default_permissions_for_role("admin");

        assert!(check_action_permission("delete", "product", &perms).is_some());
        assert!(check_action_permission("note", "unit", &perms).is_some());
        assert!(check_action_permission("export", "order", &perms).is_some());
    }

    #[test]
    fn test_viewer_role_permissions() {
        let perms = default_permissions_for_role("viewer");

        assert!(check_action_permission("delete", "product", &perms).is_none());
        assert!(check_action_permission("note", "unit", &perms).is_none());
        assert!(check_action_permission("view", "order", &perms).is_some());
    }
}
