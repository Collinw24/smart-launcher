//! Launcher commands (quick actions).
//!
//! Commands are actions users can trigger from the launcher. Commands can be:
//! - Static (defined at startup)
//! - Dynamic (computed based on context)
//! - Contextual (only shown when relevant entity is selected)
//!
//! ## Registering Commands
//!
//! Commands are typically registered by your application at startup:
//!
//! ```ignore
//! let mut registry = CommandRegistry::new();
//!
//! registry.register(CommandDefinition {
//!     id: "new-order",
//!     label: "New Order",
//!     description: "Create a new order",
//!     icon: "plus",
//!     href: "/orders/new",
//!     category: "Quick Actions",
//!     required_permissions: vec!["orders:create"],
//!     ..Default::default()
//! });
//!
//! // Pass to launcher state
//! let state = create_state_with_commands(pool, registry, commands).await;
//! ```

use serde::{Deserialize, Serialize};

/// Parameter types for command inputs.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamType {
    Text,
    EntityRef(String),
    Date,
    DateTime,
    Duration,
    Select(Vec<SelectOption>),
    Boolean,
}

impl Default for ParamType {
    fn default() -> Self {
        Self::Text
    }
}

/// Option for select-type parameters.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
}

/// Parameter definition for a command.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandParam {
    pub name: String,
    pub label: String,
    pub param_type: ParamType,
    #[serde(default)]
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
}

/// A launcher command ready for the frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherCommand {
    pub id: String,
    pub label: String,
    pub description: String,
    pub icon: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    pub href: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub required_permissions: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub keywords: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub params: Vec<CommandParam>,
    #[serde(default)]
    pub is_contextual: bool,
    #[serde(default)]
    pub is_destructive: bool,
    #[serde(default)]
    pub score: f64,
}

impl LauncherCommand {
    pub fn new(id: &str, label: &str, description: &str, icon: &str, href: &str) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            description: description.to_string(),
            icon: icon.to_string(),
            shortcut: None,
            href: href.to_string(),
            category: None,
            required_permissions: vec![],
            keywords: vec![],
            params: vec![],
            is_contextual: false,
            is_destructive: false,
            score: 0.0,
        }
    }

    pub fn with_shortcut(mut self, shortcut: &str) -> Self {
        self.shortcut = Some(shortcut.to_string());
        self
    }

    pub fn with_category(mut self, category: &str) -> Self {
        self.category = Some(category.to_string());
        self
    }

    pub fn with_permission(mut self, permission: &str) -> Self {
        self.required_permissions.push(permission.to_string());
        self
    }

    pub fn with_keywords(mut self, keywords: &[&str]) -> Self {
        self.keywords = keywords.iter().map(|s| s.to_string()).collect();
        self
    }

    pub fn contextual(mut self) -> Self {
        self.is_contextual = true;
        self
    }

    pub fn destructive(mut self) -> Self {
        self.is_destructive = true;
        self
    }
}

/// Registry for launcher commands.
///
/// Commands are registered at startup and filtered by permissions at runtime.
#[derive(Debug, Clone, Default)]
pub struct CommandRegistry {
    commands: Vec<LauncherCommand>,
}

impl CommandRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, command: LauncherCommand) {
        self.commands.push(command);
    }

    pub fn all(&self) -> &[LauncherCommand] {
        &self.commands
    }

    pub fn get(&self, id: &str) -> Option<&LauncherCommand> {
        self.commands.iter().find(|c| c.id == id)
    }
}

/// Get commands filtered by permissions.
///
/// Supports permission wildcards (e.g., `"orders:*"` matches `"orders:create"`).
pub fn get_commands(user_permissions: &[String]) -> Vec<LauncherCommand> {
    // Return empty by default - commands should be registered by the application
    // This is a placeholder for backwards compatibility
    let _ = user_permissions;
    vec![]
}

/// Get commands from a registry, filtered by permissions and context.
pub fn get_commands_filtered(
    registry: &CommandRegistry,
    user_permissions: &[String],
    context: Option<&str>,
) -> Vec<LauncherCommand> {
    registry
        .commands
        .iter()
        .filter(|cmd| {
            // Filter by context
            if cmd.is_contextual && context.is_none() {
                return false;
            }

            // Filter by permissions
            if cmd.required_permissions.is_empty() {
                return true;
            }

            cmd.required_permissions.iter().any(|required| {
                user_permissions.iter().any(|user_perm| {
                    user_perm == required
                        || user_perm == "*"
                        || (user_perm.ends_with(":*")
                            && required.starts_with(user_perm.trim_end_matches(":*")))
                })
            })
        })
        .cloned()
        .collect()
}

/// Filter commands by query and compute relevance scores.
pub fn filter_commands(commands: &[LauncherCommand], query: &str) -> Vec<LauncherCommand> {
    let query_lower = query.to_lowercase();

    let mut scored: Vec<_> = commands
        .iter()
        .filter_map(|cmd| {
            let mut score = 0.0;

            // Exact shortcut match (highest priority)
            if cmd
                .shortcut
                .as_ref()
                .map(|s| s.to_lowercase() == query_lower)
                .unwrap_or(false)
            {
                score += 1.0;
            }

            // Label starts with query (high priority)
            if cmd.label.to_lowercase().starts_with(&query_lower) {
                score += 0.9;
            } else if cmd.label.to_lowercase().contains(&query_lower) {
                score += 0.7;
            }

            // Keyword exact match
            if cmd
                .keywords
                .iter()
                .any(|kw| kw.to_lowercase() == query_lower)
            {
                score += 0.85;
            }

            // Keyword prefix match
            if cmd
                .keywords
                .iter()
                .any(|kw| kw.to_lowercase().starts_with(&query_lower))
            {
                score += 0.6;
            }

            // Description contains
            if cmd.description.to_lowercase().contains(&query_lower) {
                score += 0.3;
            }

            if score > 0.0 {
                let mut result = cmd.clone();
                result.score = score;
                Some(result)
            } else {
                None
            }
        })
        .collect();

    scored.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    scored
}

/// Get quick actions for the zero-state (no query).
pub fn get_quick_actions(user_permissions: &[String]) -> Vec<LauncherCommand> {
    let commands = get_commands(user_permissions);
    commands.into_iter().take(6).collect()
}

/// Get quick actions from a registry.
pub fn get_quick_actions_from_registry(
    registry: &CommandRegistry,
    user_permissions: &[String],
) -> Vec<LauncherCommand> {
    let commands = get_commands_filtered(registry, user_permissions, None);
    commands.into_iter().take(6).collect()
}

/// Group commands by category.
pub fn group_by_category(commands: Vec<LauncherCommand>) -> Vec<(String, Vec<LauncherCommand>)> {
    use std::collections::BTreeMap;

    let mut groups: BTreeMap<String, Vec<LauncherCommand>> = BTreeMap::new();

    for cmd in commands {
        let category = cmd.category.clone().unwrap_or_else(|| "Other".to_string());
        groups.entry(category).or_default().push(cmd);
    }

    let category_order = |cat: &str| -> u8 {
        match cat {
            "Quick Actions" => 0,
            "Navigation" => 1,
            "Tools" => 2,
            "Search" => 3,
            "Settings" => 4,
            _ => 5,
        }
    };

    let mut result: Vec<_> = groups.into_iter().collect();
    result.sort_by(|a, b| category_order(&a.0).cmp(&category_order(&b.0)));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_builder() {
        let cmd = LauncherCommand::new("test", "Test Command", "A test", "icon", "/test")
            .with_shortcut("T")
            .with_category("Testing")
            .with_permission("test:read")
            .with_keywords(&["test", "demo"]);

        assert_eq!(cmd.id, "test");
        assert_eq!(cmd.shortcut, Some("T".to_string()));
        assert_eq!(cmd.category, Some("Testing".to_string()));
        assert!(cmd.required_permissions.contains(&"test:read".to_string()));
    }

    #[test]
    fn test_filter_commands() {
        let commands = vec![
            LauncherCommand::new(
                "new-order",
                "New Order",
                "Create order",
                "plus",
                "/orders/new",
            )
            .with_keywords(&["order", "create"]),
            LauncherCommand::new(
                "view-orders",
                "View Orders",
                "List orders",
                "list",
                "/orders",
            )
            .with_keywords(&["orders", "list"]),
        ];

        let filtered = filter_commands(&commands, "order");
        assert_eq!(filtered.len(), 2);
        assert!(filtered[0].score > 0.0);
    }

    #[test]
    fn test_permission_filtering() {
        let mut registry = CommandRegistry::new();
        registry.register(
            LauncherCommand::new("admin-cmd", "Admin", "Admin only", "lock", "/admin")
                .with_permission("admin:access"),
        );
        registry.register(LauncherCommand::new(
            "public-cmd",
            "Public",
            "No perms needed",
            "globe",
            "/public",
        ));

        let user_perms = vec!["read".to_string()];
        let filtered = get_commands_filtered(&registry, &user_perms, None);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, "public-cmd");

        let admin_perms = vec!["admin:access".to_string()];
        let filtered = get_commands_filtered(&registry, &admin_perms, None);
        assert_eq!(filtered.len(), 2);
    }

    #[test]
    fn test_wildcard_permissions() {
        let mut registry = CommandRegistry::new();
        registry.register(
            LauncherCommand::new("orders-create", "Create", "Create order", "plus", "/new")
                .with_permission("orders:create"),
        );
        registry.register(
            LauncherCommand::new("orders-delete", "Delete", "Delete order", "trash", "/del")
                .with_permission("orders:delete"),
        );

        let wildcard_perms = vec!["orders:*".to_string()];
        let filtered = get_commands_filtered(&registry, &wildcard_perms, None);
        assert_eq!(filtered.len(), 2);
    }
}
