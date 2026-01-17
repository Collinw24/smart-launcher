//! Deep paths registry for smart navigation.
//!
//! Defines the available deep paths (tabs, actions, views) for each entity type.
//! These allow users to jump directly to specific areas within an entity.

use super::models::{DeepPath, EntityType};

pub fn get_deep_paths(entity_type: EntityType) -> Vec<DeepPath> {
    match entity_type {
        EntityType::Unit => vec![
            DeepPath {
                label: "Residents",
                icon: "users",
                path: "?tab=residents",
                is_action: false,
                action: None,
            },
            DeepPath {
                label: "Vehicles",
                icon: "car",
                path: "?tab=vehicles",
                is_action: false,
                action: None,
            },
            DeepPath {
                label: "Passes",
                icon: "ticket",
                path: "?tab=passes",
                is_action: false,
                action: None,
            },
            DeepPath {
                label: "Guest Passes",
                icon: "clock",
                path: "?tab=guests",
                is_action: false,
                action: None,
            },
            DeepPath {
                label: "Issue Guest Pass",
                icon: "plus",
                path: "#issue-guest-pass",
                is_action: true,
                action: Some("issue_guest_pass"),
            },
            DeepPath {
                label: "Activity",
                icon: "activity",
                path: "?tab=activity",
                is_action: false,
                action: None,
            },
        ],
        EntityType::Person => vec![
            DeepPath {
                label: "Vehicles",
                icon: "car",
                path: "?tab=vehicles",
                is_action: false,
                action: None,
            },
            DeepPath {
                label: "Passes",
                icon: "ticket",
                path: "?tab=passes",
                is_action: false,
                action: None,
            },
            DeepPath {
                label: "Activity",
                icon: "activity",
                path: "?tab=activity",
                is_action: false,
                action: None,
            },
            DeepPath {
                label: "Add Vehicle",
                icon: "plus",
                path: "#add-vehicle",
                is_action: true,
                action: Some("add_vehicle"),
            },
        ],
        EntityType::Vehicle => vec![
            DeepPath {
                label: "Pass History",
                icon: "history",
                path: "?tab=passes",
                is_action: false,
                action: None,
            },
            DeepPath {
                label: "Violations",
                icon: "alert-triangle",
                path: "?tab=violations",
                is_action: false,
                action: None,
            },
            DeepPath {
                label: "Issue Pass",
                icon: "ticket",
                path: "#issue-pass",
                is_action: true,
                action: Some("issue_pass"),
            },
        ],
        EntityType::Pass => vec![
            DeepPath {
                label: "History",
                icon: "history",
                path: "?tab=history",
                is_action: false,
                action: None,
            },
            DeepPath {
                label: "Suspend",
                icon: "pause",
                path: "#suspend",
                is_action: true,
                action: Some("suspend_pass"),
            },
            DeepPath {
                label: "Replace",
                icon: "refresh-cw",
                path: "#replace",
                is_action: true,
                action: Some("replace_pass"),
            },
        ],
        EntityType::GuestPass => vec![
            DeepPath {
                label: "Extend",
                icon: "clock",
                path: "#extend",
                is_action: true,
                action: Some("extend_guest_pass"),
            },
            DeepPath {
                label: "Revoke",
                icon: "x",
                path: "#revoke",
                is_action: true,
                action: Some("revoke_guest_pass"),
            },
        ],
        EntityType::Setting => vec![],
        EntityType::Command => vec![],
        EntityType::Lease => vec![
            DeepPath {
                label: "Documents",
                icon: "file-text",
                path: "?tab=documents",
                is_action: false,
                action: None,
            },
            DeepPath {
                label: "Signatures",
                icon: "pen-tool",
                path: "?tab=signatures",
                is_action: false,
                action: None,
            },
            DeepPath {
                label: "Send for Signing",
                icon: "send",
                path: "#send",
                is_action: true,
                action: Some("send_lease"),
            },
        ],
        EntityType::TeamMember => vec![
            DeepPath {
                label: "Activity",
                icon: "activity",
                path: "?tab=activity",
                is_action: false,
                action: None,
            },
            DeepPath {
                label: "Permissions",
                icon: "shield",
                path: "?tab=permissions",
                is_action: false,
                action: None,
            },
        ],
        EntityType::Prospect => vec![
            DeepPath {
                label: "Activity",
                icon: "activity",
                path: "?tab=activity",
                is_action: false,
                action: None,
            },
            DeepPath {
                label: "Convert to Resident",
                icon: "user-check",
                path: "#convert",
                is_action: true,
                action: Some("convert_prospect"),
            },
        ],
    }
}

pub fn get_contextual_deep_paths(
    entity_type: EntityType,
    context: &ContextHints,
) -> Vec<DeepPath> {
    let all_paths = get_deep_paths(entity_type);

    if context.is_empty() {
        return all_paths;
    }

    let mut paths = all_paths;

    match entity_type {
        EntityType::Unit => {
            if context.recent_guest_activity {
                if let Some(pos) = paths.iter().position(|p| p.label == "Guest Passes") {
                    let path = paths.remove(pos);
                    paths.insert(0, path);
                }
            }
            if context.has_violations {
                paths.insert(0, DeepPath {
                    label: "Violations",
                    icon: "alert-triangle",
                    path: "?tab=violations",
                    is_action: false,
                    action: None,
                });
            }
        }
        EntityType::Person => {
            if context.needs_vehicle {
                if let Some(pos) = paths.iter().position(|p| p.action == Some("add_vehicle")) {
                    let path = paths.remove(pos);
                    paths.insert(0, path);
                }
            }
        }
        _ => {}
    }

    paths
}

#[derive(Debug, Default)]
pub struct ContextHints {
    pub recent_guest_activity: bool,
    pub has_violations: bool,
    pub needs_vehicle: bool,
    pub is_move_in_day: bool,
    pub has_pending_actions: bool,
}

impl ContextHints {
    pub fn is_empty(&self) -> bool {
        !self.recent_guest_activity
            && !self.has_violations
            && !self.needs_vehicle
            && !self.is_move_in_day
            && !self.has_pending_actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unit_deep_paths() {
        let paths = get_deep_paths(EntityType::Unit);
        assert!(!paths.is_empty());
        assert!(paths.iter().any(|p| p.label == "Residents"));
        assert!(paths.iter().any(|p| p.label == "Vehicles"));
    }

    #[test]
    fn test_contextual_reordering() {
        let context = ContextHints {
            recent_guest_activity: true,
            ..Default::default()
        };
        let paths = get_contextual_deep_paths(EntityType::Unit, &context);
        assert_eq!(paths[0].label, "Guest Passes");
    }
}
