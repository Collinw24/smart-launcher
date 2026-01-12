//! Launcher commands (quick actions).
//!
//! Commands are actions users can trigger from the launcher,
//! like "New Guest Pass" or "Register Vehicle".

use serde::{Deserialize, Serialize};

/// A launcher command (quick action).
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
    #[serde(default)]
    pub score: f64,
}

/// Get all available commands for a user.
pub fn get_commands(user_permissions: &[String]) -> Vec<LauncherCommand> {
    let all_commands = vec![
        // Parking commands
        LauncherCommand {
            id: "new-guest-pass".to_string(),
            label: "New Guest Pass".to_string(),
            description: "Issue a temporary parking pass".to_string(),
            icon: "clock".to_string(),
            shortcut: Some("G".to_string()),
            href: "/parking/guest-passes/new".to_string(),
            category: Some("Parking".to_string()),
            required_permissions: vec!["parking:guest_pass:create".to_string()],
            keywords: vec!["guest".to_string(), "visitor".to_string(), "temporary".to_string(), "issue".to_string(), "gue".to_string()],
            score: 0.0,
        },
        LauncherCommand {
            id: "register-vehicle".to_string(),
            label: "Register Vehicle".to_string(),
            description: "Add a vehicle to a resident".to_string(),
            icon: "car".to_string(),
            shortcut: Some("V".to_string()),
            href: "/parking/vehicles/new".to_string(),
            category: Some("Parking".to_string()),
            required_permissions: vec!["parking:vehicle:create".to_string()],
            keywords: vec!["vehicle".to_string(), "car".to_string(), "plate".to_string(), "add".to_string(), "new".to_string()],
            score: 0.0,
        },
        LauncherCommand {
            id: "issue-pass".to_string(),
            label: "Issue Parking Pass".to_string(),
            description: "Create a new parking pass".to_string(),
            icon: "ticket".to_string(),
            shortcut: Some("P".to_string()),
            href: "/parking/passes/new".to_string(),
            category: Some("Parking".to_string()),
            required_permissions: vec!["parking:pass:create".to_string()],
            keywords: vec!["pass".to_string(), "parking".to_string(), "issue".to_string(), "create".to_string(), "new".to_string()],
            score: 0.0,
        },

        // People commands
        LauncherCommand {
            id: "add-resident".to_string(),
            label: "Add Resident".to_string(),
            description: "Add a new resident to a unit".to_string(),
            icon: "user-plus".to_string(),
            shortcut: Some("R".to_string()),
            href: "/people/residents/new".to_string(),
            category: Some("People".to_string()),
            required_permissions: vec!["people:resident:create".to_string()],
            keywords: vec!["resident".to_string(), "person".to_string(), "add".to_string(), "new".to_string(), "move".to_string(), "in".to_string()],
            score: 0.0,
        },
        LauncherCommand {
            id: "new-prospect".to_string(),
            label: "New Prospect".to_string(),
            description: "Create a new prospect lead".to_string(),
            icon: "user-plus".to_string(),
            shortcut: None,
            href: "/people/prospects/new".to_string(),
            category: Some("People".to_string()),
            required_permissions: vec!["people:prospect:create".to_string()],
            keywords: vec!["prospect".to_string(), "lead".to_string(), "tour".to_string(), "leasing".to_string(), "new".to_string()],
            score: 0.0,
        },

        // Unit commands
        LauncherCommand {
            id: "view-units".to_string(),
            label: "View All Units".to_string(),
            description: "Browse all property units".to_string(),
            icon: "home".to_string(),
            shortcut: Some("U".to_string()),
            href: "/units".to_string(),
            category: Some("Units".to_string()),
            required_permissions: vec!["units:read".to_string()],
            keywords: vec!["unit".to_string(), "units".to_string(), "apartment".to_string(), "browse".to_string(), "all".to_string()],
            score: 0.0,
        },

        // Search shortcuts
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
            score: 0.0,
        },
    ];

    // Filter by permissions
    all_commands
        .into_iter()
        .filter(|cmd| {
            cmd.required_permissions.is_empty()
                || cmd
                    .required_permissions
                    .iter()
                    .any(|p| user_permissions.contains(p))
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
    // Return first 4 most useful commands
    commands.into_iter().take(4).collect()
}
