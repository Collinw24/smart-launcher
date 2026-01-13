//! Command definitions for the Smart Launcher.
//!
//! Modules contribute commands via the `Module::commands()` trait method.
//! Commands can be global, contextual, or parameterized.

use serde::{Deserialize, Serialize};

/// A command that can be triggered from the Smart Launcher.
#[derive(Debug, Clone, Serialize)]
pub struct CommandDefinition {
    /// Unique command ID (e.g., "parking.new_guest_pass")
    pub id: &'static str,
    /// Display label (e.g., "New Guest Pass")
    pub label: &'static str,
    /// Brief description
    pub description: &'static str,
    /// Lucide icon name
    pub icon: &'static str,
    /// Keyboard shortcut (e.g., "G")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<&'static str>,
    /// Command category
    pub category: CommandCategory,
    /// Navigation href (for simple commands) or action endpoint
    pub href: &'static str,
    /// Whether this is a contextual command
    #[serde(default)]
    pub is_contextual: bool,
    /// Context patterns this command applies to (e.g., "/units/:id")
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub context_patterns: Vec<&'static str>,
    /// Parameters for parameterized commands
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub params: Vec<CommandParam>,
    /// Required permissions to see/execute this command
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub required_permissions: Vec<&'static str>,
    /// Whether this command is destructive (requires confirmation)
    #[serde(default)]
    pub is_destructive: bool,
    /// Keywords for search matching
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub keywords: Vec<&'static str>,
}

/// Command categories for visual grouping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandCategory {
    /// Create/add entities
    QuickAction,
    /// Navigate to pages/entities
    Navigation,
    /// Batch operations, reports, utilities
    Tools,
    /// Settings and configuration
    Settings,
    /// Search shortcuts
    Search,
}

impl CommandCategory {
    pub fn label(&self) -> &'static str {
        match self {
            CommandCategory::QuickAction => "Quick Actions",
            CommandCategory::Navigation => "Navigation",
            CommandCategory::Tools => "Tools",
            CommandCategory::Settings => "Settings",
            CommandCategory::Search => "Search",
        }
    }

    pub fn order(&self) -> u8 {
        match self {
            CommandCategory::QuickAction => 0,
            CommandCategory::Navigation => 1,
            CommandCategory::Tools => 2,
            CommandCategory::Search => 3,
            CommandCategory::Settings => 4,
        }
    }
}

/// A parameter for parameterized commands.
/// Note: Only serializable, not deserializable due to &'static str fields.
#[derive(Debug, Clone, Serialize)]
pub struct CommandParam {
    /// Parameter name (e.g., "unit")
    pub name: &'static str,
    /// Display label (e.g., "Select Unit")
    pub label: &'static str,
    /// Parameter type
    pub param_type: ParamType,
    /// Whether this parameter is required
    #[serde(default)]
    pub required: bool,
    /// Default value (as JSON string)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<&'static str>,
    /// Placeholder text
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<&'static str>,
}

/// Parameter types for command parameters.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamType {
    /// Free-form text input
    Text,
    /// Entity reference with autocomplete
    EntityRef(EntityRefType),
    /// Date picker
    Date,
    /// Date + time picker
    DateTime,
    /// Duration (e.g., "48h", "7d")
    Duration,
    /// Select from predefined options
    Select(Vec<ParamSelectOption>),
    /// Boolean toggle
    Boolean,
    /// License plate (with formatting)
    LicensePlate,
}

/// Option for select parameter type (owned strings for serialization).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParamSelectOption {
    pub value: String,
    pub label: String,
}

/// Entity types for entity reference parameters.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityRefType {
    Unit,
    Person,
    Resident,
    Vehicle,
    Pass,
    Prospect,
    Property,
}

/// Context information passed to contextual command filtering.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandContext {
    /// Current route path (e.g., "/units/abc123")
    pub route: String,
    /// Entity type if on an entity page
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_type: Option<String>,
    /// Entity ID if on an entity page
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_id: Option<String>,
    /// User role
    pub user_role: String,
}

impl CommandContext {
    pub fn matches_pattern(&self, pattern: &str) -> bool {
        let route_parts: Vec<&str> = self.route.trim_matches('/').split('/').collect();
        let pattern_parts: Vec<&str> = pattern.trim_matches('/').split('/').collect();

        if route_parts.len() != pattern_parts.len() {
            return false;
        }

        for (route_part, pattern_part) in route_parts.iter().zip(pattern_parts.iter()) {
            if pattern_part.starts_with(':') {
                continue;
            }
            if route_part != pattern_part {
                return false;
            }
        }

        true
    }

    pub fn extract_param(&self, pattern: &str, param_name: &str) -> Option<String> {
        let route_parts: Vec<&str> = self.route.trim_matches('/').split('/').collect();
        let pattern_parts: Vec<&str> = pattern.trim_matches('/').split('/').collect();

        for (i, pattern_part) in pattern_parts.iter().enumerate() {
            if pattern_part.starts_with(':') && &pattern_part[1..] == param_name {
                return route_parts.get(i).map(|s| s.to_string());
            }
        }

        None
    }
}

/// Response for parameter suggestions.
#[derive(Debug, Clone, Serialize)]
pub struct ParamSuggestion {
    pub value: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub score: f64,
}

/// Filter commands based on context.
pub fn filter_contextual_commands(
    commands: &[CommandDefinition],
    context: &CommandContext,
) -> Vec<CommandDefinition> {
    commands
        .iter()
        .filter(|cmd| {
            if !cmd.is_contextual {
                return true;
            }
            cmd.context_patterns
                .iter()
                .any(|pattern| context.matches_pattern(pattern))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_context_pattern_matching() {
        let ctx = CommandContext {
            route: "/units/abc123".to_string(),
            entity_type: Some("unit".to_string()),
            entity_id: Some("abc123".to_string()),
            user_role: "property_admin".to_string(),
        };

        assert!(ctx.matches_pattern("/units/:id"));
        assert!(!ctx.matches_pattern("/people/:id"));
        assert!(!ctx.matches_pattern("/units"));
    }

    #[test]
    fn test_extract_param() {
        let ctx = CommandContext {
            route: "/units/abc123/vehicles".to_string(),
            entity_type: Some("unit".to_string()),
            entity_id: Some("abc123".to_string()),
            user_role: "property_admin".to_string(),
        };

        assert_eq!(
            ctx.extract_param("/units/:id/vehicles", "id"),
            Some("abc123".to_string())
        );
    }
}
