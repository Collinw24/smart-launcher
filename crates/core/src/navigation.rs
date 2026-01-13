//! Navigation, quick actions, and dashboard card definitions.
//!
//! Modules define how they appear in the shell (sidebar, command palette, dashboard).
//!
//! Note: Definition types with `&'static str` fields only derive Serialize.

use serde::Serialize;

/// Query for dynamic badge content.
#[derive(Debug, Clone, Serialize)]
pub struct BadgeQuery {
    /// Metric ID to display (e.g., "parking.expiring-soon")
    pub metric: &'static str,
}

/// Sidebar navigation entry.
#[derive(Debug, Clone, Serialize)]
pub struct NavigationEntry {
    /// Display label
    pub label: &'static str,
    /// Icon name (lucide icon)
    pub icon: &'static str,
    /// Navigation path
    pub path: &'static str,
    /// Required permission
    pub permission: &'static str,
    /// Optional badge showing a count
    pub badge: Option<BadgeQuery>,
    /// Sort order (lower = higher in list)
    pub order: u32,
    /// Sub-navigation items
    #[serde(default)]
    pub children: Vec<NavigationChild>,
}

/// Child navigation item under a parent.
#[derive(Debug, Clone, Serialize)]
pub struct NavigationChild {
    /// Display label
    pub label: &'static str,
    /// Icon name (lucide icon)
    pub icon: &'static str,
    /// Navigation path
    pub path: &'static str,
    /// Required permission
    pub permission: &'static str,
}

/// Type of action triggered by a quick action.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ActionType {
    /// Open a modal dialog
    Modal { modal: &'static str },
    /// Navigate to a URL
    Navigate { path: &'static str },
    /// Execute a command
    Command { command: &'static str },
}

/// Quick action for command palette (Cmd+K).
#[derive(Debug, Clone, Serialize)]
pub struct QuickAction {
    /// Unique action ID
    pub id: &'static str,
    /// Display label
    pub label: &'static str,
    /// Description shown in palette
    pub description: &'static str,
    /// Icon name
    pub icon: &'static str,
    /// Required permission
    pub permission: &'static str,
    /// Action to perform
    pub action: ActionType,
    /// Search keywords
    pub keywords: Vec<&'static str>,
}

/// Size of dashboard card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CardSize {
    Small,
    Medium,
    Large,
    Full,
}

/// Dashboard card definition.
#[derive(Debug, Clone, Serialize)]
pub struct DashboardCard {
    /// Unique card ID
    pub id: &'static str,
    /// Card title
    pub title: &'static str,
    /// Required permission
    pub permission: &'static str,
    /// React component name to render
    pub component: &'static str,
    /// Card size
    pub size: CardSize,
    /// Sort order
    pub order: u32,
}
