//! Launcher commands (quick actions).
//!
//! Commands are actions users can trigger from the launcher.
//! Commands are aggregated from all modules via the Module trait.

use crm_core::{CommandContext, CommandDefinition, CommandParam, EntityRefType, ParamType, filter_contextual_commands};
use serde::{Deserialize, Serialize};

/// Owned entity ref type for serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LauncherEntityRefType {
    Unit,
    Person,
    Resident,
    Vehicle,
    Pass,
    Prospect,
    Property,
}

impl From<&EntityRefType> for LauncherEntityRefType {
    fn from(t: &EntityRefType) -> Self {
        match t {
            EntityRefType::Unit => Self::Unit,
            EntityRefType::Person => Self::Person,
            EntityRefType::Resident => Self::Resident,
            EntityRefType::Vehicle => Self::Vehicle,
            EntityRefType::Pass => Self::Pass,
            EntityRefType::Prospect => Self::Prospect,
            EntityRefType::Property => Self::Property,
        }
    }
}

/// Owned select option for serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherSelectOption {
    pub value: String,
    pub label: String,
}

/// Owned param type for serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LauncherParamType {
    Text,
    EntityRef(LauncherEntityRefType),
    Date,
    DateTime,
    Duration,
    Select(Vec<LauncherSelectOption>),
    Boolean,
    LicensePlate,
}

impl From<&ParamType> for LauncherParamType {
    fn from(t: &ParamType) -> Self {
        match t {
            ParamType::Text => Self::Text,
            ParamType::EntityRef(e) => Self::EntityRef(LauncherEntityRefType::from(e)),
            ParamType::Date => Self::Date,
            ParamType::DateTime => Self::DateTime,
            ParamType::Duration => Self::Duration,
            ParamType::Select(opts) => Self::Select(
                opts.iter()
                    .map(|o| LauncherSelectOption {
                        value: o.value.clone(),
                        label: o.label.clone(),
                    })
                    .collect(),
            ),
            ParamType::Boolean => Self::Boolean,
            ParamType::LicensePlate => Self::LicensePlate,
        }
    }
}

/// Owned command param for serialization.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherCommandParam {
    pub name: String,
    pub label: String,
    pub param_type: LauncherParamType,
    #[serde(default)]
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
}

impl From<&CommandParam> for LauncherCommandParam {
    fn from(p: &CommandParam) -> Self {
        Self {
            name: p.name.to_string(),
            label: p.label.to_string(),
            param_type: LauncherParamType::from(&p.param_type),
            required: p.required,
            default: p.default.map(|s| s.to_string()),
            placeholder: p.placeholder.map(|s| s.to_string()),
        }
    }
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
    pub params: Vec<LauncherCommandParam>,
    #[serde(default)]
    pub is_contextual: bool,
    #[serde(default)]
    pub is_destructive: bool,
    #[serde(default)]
    pub score: f64,
}

impl From<&CommandDefinition> for LauncherCommand {
    fn from(cmd: &CommandDefinition) -> Self {
        Self {
            id: cmd.id.to_string(),
            label: cmd.label.to_string(),
            description: cmd.description.to_string(),
            icon: cmd.icon.to_string(),
            shortcut: cmd.shortcut.map(|s| s.to_string()),
            href: cmd.href.to_string(),
            category: Some(cmd.category.label().to_string()),
            required_permissions: cmd.required_permissions.iter().map(|s| s.to_string()).collect(),
            keywords: cmd.keywords.iter().map(|s| s.to_string()).collect(),
            params: cmd.params.iter().map(LauncherCommandParam::from).collect(),
            is_contextual: cmd.is_contextual,
            is_destructive: cmd.is_destructive,
            score: 0.0,
        }
    }
}

/// Get commands from all modules, filtered by permissions and context.
pub fn get_commands_from_modules(
    module_commands: &[CommandDefinition],
    user_permissions: &[String],
    context: Option<&CommandContext>,
) -> Vec<LauncherCommand> {
    let filtered = if let Some(ctx) = context {
        filter_contextual_commands(module_commands, ctx)
    } else {
        module_commands
            .iter()
            .filter(|cmd| !cmd.is_contextual)
            .cloned()
            .collect()
    };

    filtered
        .iter()
        .filter(|cmd| {
            cmd.required_permissions.is_empty()
                || cmd.required_permissions.iter().any(|p| {
                    user_permissions.iter().any(|up| {
                        up == *p || up.ends_with(".*") && p.starts_with(up.trim_end_matches(".*"))
                    })
                })
        })
        .map(LauncherCommand::from)
        .collect()
}

/// Get all available commands for a user (legacy, for backwards compatibility).
pub fn get_commands(user_permissions: &[String]) -> Vec<LauncherCommand> {
    let all_commands = vec![
        LauncherCommand {
            id: "new-guest-pass".to_string(),
            label: "New Guest Pass".to_string(),
            description: "Issue a temporary parking pass".to_string(),
            icon: "clock".to_string(),
            shortcut: Some("G".to_string()),
            href: "/parking/guest-passes/new".to_string(),
            category: Some("Quick Actions".to_string()),
            required_permissions: vec!["parking:guest_pass:create".to_string()],
            keywords: vec!["guest".to_string(), "visitor".to_string(), "temporary".to_string(), "issue".to_string(), "gue".to_string()],
            params: vec![],
            is_contextual: false,
            is_destructive: false,
            score: 0.0,
        },
        LauncherCommand {
            id: "register-vehicle".to_string(),
            label: "Register Vehicle".to_string(),
            description: "Add a vehicle to a resident".to_string(),
            icon: "car".to_string(),
            shortcut: Some("V".to_string()),
            href: "/parking/vehicles/new".to_string(),
            category: Some("Quick Actions".to_string()),
            required_permissions: vec!["parking:vehicle:create".to_string()],
            keywords: vec!["vehicle".to_string(), "car".to_string(), "plate".to_string(), "add".to_string(), "new".to_string()],
            params: vec![],
            is_contextual: false,
            is_destructive: false,
            score: 0.0,
        },
        LauncherCommand {
            id: "issue-pass".to_string(),
            label: "Issue Parking Pass".to_string(),
            description: "Create a new parking pass".to_string(),
            icon: "ticket".to_string(),
            shortcut: Some("P".to_string()),
            href: "/parking/passes/new".to_string(),
            category: Some("Quick Actions".to_string()),
            required_permissions: vec!["parking:pass:create".to_string()],
            keywords: vec!["pass".to_string(), "parking".to_string(), "issue".to_string(), "create".to_string(), "new".to_string()],
            params: vec![],
            is_contextual: false,
            is_destructive: false,
            score: 0.0,
        },
        LauncherCommand {
            id: "add-resident".to_string(),
            label: "Add Resident".to_string(),
            description: "Add a new resident to a unit".to_string(),
            icon: "user-plus".to_string(),
            shortcut: Some("R".to_string()),
            href: "/people/residents/new".to_string(),
            category: Some("Quick Actions".to_string()),
            required_permissions: vec!["people:resident:create".to_string()],
            keywords: vec!["resident".to_string(), "person".to_string(), "add".to_string(), "new".to_string(), "move".to_string(), "in".to_string()],
            params: vec![],
            is_contextual: false,
            is_destructive: false,
            score: 0.0,
        },
        LauncherCommand {
            id: "new-prospect".to_string(),
            label: "New Prospect".to_string(),
            description: "Create a new prospect lead".to_string(),
            icon: "user-plus".to_string(),
            shortcut: None,
            href: "/people/prospects/new".to_string(),
            category: Some("Quick Actions".to_string()),
            required_permissions: vec!["people:prospect:create".to_string()],
            keywords: vec!["prospect".to_string(), "lead".to_string(), "tour".to_string(), "leasing".to_string(), "new".to_string()],
            params: vec![],
            is_contextual: false,
            is_destructive: false,
            score: 0.0,
        },
        LauncherCommand {
            id: "view-units".to_string(),
            label: "View All Units".to_string(),
            description: "Browse all property units".to_string(),
            icon: "home".to_string(),
            shortcut: Some("U".to_string()),
            href: "/units".to_string(),
            category: Some("Navigation".to_string()),
            required_permissions: vec!["units:read".to_string()],
            keywords: vec!["unit".to_string(), "units".to_string(), "apartment".to_string(), "browse".to_string(), "all".to_string()],
            params: vec![],
            is_contextual: false,
            is_destructive: false,
            score: 0.0,
        },
        LauncherCommand {
            id: "search-plate".to_string(),
            label: "Lookup License Plate".to_string(),
            description: "Search by license plate number".to_string(),
            icon: "search".to_string(),
            shortcut: Some("L".to_string()),
            href: "/parking/vehicles".to_string(),
            category: Some("Search".to_string()),
            required_permissions: vec!["parking:vehicle:read".to_string()],
            keywords: vec!["plate".to_string(), "license".to_string(), "lookup".to_string(), "search".to_string(), "find".to_string()],
            params: vec![],
            is_contextual: false,
            is_destructive: false,
            score: 0.0,
        },
    ];

    all_commands
        .into_iter()
        .filter(|cmd| {
            cmd.required_permissions.is_empty()
                || cmd.required_permissions.iter().any(|p| user_permissions.contains(p))
        })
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
            if cmd.shortcut.as_ref().map(|s| s.to_lowercase() == query_lower).unwrap_or(false) {
                score += 1.0;
            }

            // Label starts with query (high priority)
            if cmd.label.to_lowercase().starts_with(&query_lower) {
                score += 0.9;
            } else if cmd.label.to_lowercase().contains(&query_lower) {
                score += 0.7;
            }

            // Keyword exact match
            if cmd.keywords.iter().any(|kw| kw.to_lowercase() == query_lower) {
                score += 0.85;
            }

            // Keyword prefix match
            if cmd.keywords.iter().any(|kw| kw.to_lowercase().starts_with(&query_lower)) {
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

    // Sort by score descending
    scored.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    scored
}

/// Get quick actions for the zero-state (no query).
pub fn get_quick_actions(user_permissions: &[String]) -> Vec<LauncherCommand> {
    let commands = get_commands(user_permissions);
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
