//! Search models and types.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

/// Supported entity types for search.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum EntityType {
    Unit,
    Person,
    Vehicle,
    Pass,
    GuestPass,
    Setting,
    Command,
    Lease,
    TeamMember,
    Prospect,
}

impl EntityType {
    pub fn icon(&self) -> &'static str {
        match self {
            EntityType::Unit => "home",
            EntityType::Person => "user",
            EntityType::Vehicle => "car",
            EntityType::Pass => "ticket",
            EntityType::GuestPass => "clock",
            EntityType::Setting => "settings",
            EntityType::Command => "terminal",
            EntityType::Lease => "file-text",
            EntityType::TeamMember => "users",
            EntityType::Prospect => "user-plus",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            EntityType::Unit => "unit",
            EntityType::Person => "person",
            EntityType::Vehicle => "vehicle",
            EntityType::Pass => "pass",
            EntityType::GuestPass => "guest_pass",
            EntityType::Setting => "setting",
            EntityType::Command => "command",
            EntityType::Lease => "lease",
            EntityType::TeamMember => "team_member",
            EntityType::Prospect => "prospect",
        }
    }
}

/// A deep path into an entity - a specific tab, action, or view.
#[derive(Debug, Clone, Serialize)]
pub struct DeepPath {
    /// Display label (e.g., "Vehicles", "Issue Pass")
    pub label: &'static str,
    /// Icon name
    pub icon: &'static str,
    /// Path suffix to append to entity href (e.g., "?tab=vehicles")
    pub path: &'static str,
    /// Whether this is an action (opens modal) vs navigation
    #[serde(default)]
    pub is_action: bool,
    /// Action type if is_action is true (e.g., "issue_guest_pass")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<&'static str>,
}

/// A single search result.
#[derive(Debug, Clone, Serialize)]
pub struct SearchResult {
    pub id: String,
    #[serde(rename = "type")]
    pub entity_type: EntityType,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub icon: &'static str,
    pub href: String,
    pub score: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub match_reason: Option<String>,
    /// Deep paths - specific destinations within this entity
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub deep_paths: Vec<DeepPath>,
    /// Context hint - why this result is relevant right now
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_hint: Option<String>,
}

/// Match type for ranking.
#[derive(Debug, Clone, Copy)]
pub enum MatchType {
    Exact,
    Prefix,
    Contains,
    Fuzzy,
}

impl MatchType {
    pub fn as_str(&self) -> &'static str {
        match self {
            MatchType::Exact => "exact",
            MatchType::Prefix => "prefix",
            MatchType::Contains => "contains",
            MatchType::Fuzzy => "fuzzy",
        }
    }

    pub fn base_score(&self) -> f64 {
        match self {
            MatchType::Exact => 1.0,
            MatchType::Prefix => 0.9,
            MatchType::Contains => 0.7,
            MatchType::Fuzzy => 0.5,
        }
    }
}

/// Search request parameters.
#[derive(Debug, Deserialize)]
pub struct SearchParams {
    pub q: String,
    pub property_id: String,
    #[serde(default)]
    pub types: Option<Vec<String>>,
    #[serde(default = "default_limit")]
    pub limit: i32,
}

fn default_limit() -> i32 {
    5
}

/// Search response metadata.
#[derive(Debug, Serialize)]
pub struct SearchMeta {
    pub query: String,
    pub duration_ms: u64,
    pub total: usize,
    pub personalized: bool,
}

/// Action context when query includes an action (e.g., "204 /note Leaking faucet").
#[derive(Debug, Serialize)]
pub struct ActionContext {
    pub action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_entity: Option<String>,
}

/// Full search response.
#[derive(Debug, Serialize)]
pub struct SearchResponse {
    pub results: Vec<SearchResult>,
    pub commands: Vec<super::super::commands::LauncherCommand>,
    pub meta: SearchMeta,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action_context: Option<ActionContext>,
}

/// Suggestions request parameters.
#[derive(Debug, Deserialize)]
pub struct SuggestionsParams {
    pub property_id: String,
}

/// Zero-state suggestions response.
#[derive(Debug, Serialize)]
pub struct SuggestionsResponse {
    pub recent: Vec<SearchResult>,
    pub suggested: Vec<SearchResult>,
    pub quick_actions: Vec<super::super::commands::LauncherCommand>,
}

// Database row types

#[derive(Debug, FromRow)]
pub struct UnitRow {
    pub id: String,
    pub label: String,
    pub property_name: Option<String>,
    pub resident_count: Option<i64>,
    pub match_type: Option<String>,
}

#[derive(Debug, FromRow)]
pub struct PersonRow {
    pub id: String,
    pub first_name: String,
    pub last_name: String,
    pub full_name: Option<String>,
    pub email: Option<String>,
    pub person_type: String,
    pub unit_label: Option<String>,
    pub match_type: Option<String>,
}

#[derive(Debug, FromRow)]
pub struct VehicleRow {
    pub id: String,
    pub plate: String,
    pub make: Option<String>,
    pub model: Option<String>,
    pub color: Option<String>,
    pub unit_label: Option<String>,
    pub match_type: Option<String>,
}

#[derive(Debug, FromRow)]
pub struct PassRow {
    pub id: String,
    pub pass_code: String,
    pub category: String,
    pub status: String,
    pub unit_label: Option<String>,
    pub match_type: Option<String>,
}

// Conversions

impl From<UnitRow> for SearchResult {
    fn from(row: UnitRow) -> Self {
        let match_type = row.match_type.as_deref().unwrap_or("prefix");
        let subtitle = match (row.property_name, row.resident_count) {
            (Some(prop), Some(count)) if count > 0 => {
                Some(format!("{} - {} resident{}", prop, count, if count == 1 { "" } else { "s" }))
            }
            (Some(prop), _) => Some(prop),
            _ => None,
        };
        let href = format!("/units/{}", row.id);
        let deep_paths = super::deep_paths::get_deep_paths(EntityType::Unit);

        SearchResult {
            id: row.id,
            entity_type: EntityType::Unit,
            title: format!("Unit {}", row.label),
            subtitle,
            icon: EntityType::Unit.icon(),
            href,
            score: MatchType::Prefix.base_score(),
            match_reason: Some(match_type.to_string()),
            deep_paths,
            context_hint: None,
        }
    }
}

impl From<PersonRow> for SearchResult {
    fn from(row: PersonRow) -> Self {
        let match_type = row.match_type.as_deref().unwrap_or("prefix");
        let subtitle = match (&row.unit_label, row.person_type.as_str()) {
            (Some(unit), "resident") => Some(format!("Resident - Unit {}", unit)),
            (None, "resident") => Some("Resident".to_string()),
            (_, ptype) => Some(ptype.replace('_', " ")),
        };
        let href = format!("/people/{}", row.id);
        let deep_paths = super::deep_paths::get_deep_paths(EntityType::Person);

        SearchResult {
            id: row.id,
            entity_type: EntityType::Person,
            title: format!("{} {}", row.first_name, row.last_name),
            subtitle,
            icon: EntityType::Person.icon(),
            href,
            score: MatchType::Prefix.base_score(),
            match_reason: Some(match_type.to_string()),
            deep_paths,
            context_hint: None,
        }
    }
}

impl From<VehicleRow> for SearchResult {
    fn from(row: VehicleRow) -> Self {
        let match_type = row.match_type.as_deref().unwrap_or("prefix");
        let subtitle = match (&row.make, &row.model, &row.unit_label) {
            (Some(make), Some(model), Some(unit)) => Some(format!("{} {} - Unit {}", make, model, unit)),
            (Some(make), Some(model), None) => Some(format!("{} {}", make, model)),
            (_, _, Some(unit)) => Some(format!("Unit {}", unit)),
            _ => None,
        };
        let href = format!("/parking/vehicles/{}", row.id);
        let deep_paths = super::deep_paths::get_deep_paths(EntityType::Vehicle);

        SearchResult {
            id: row.id,
            entity_type: EntityType::Vehicle,
            title: row.plate.to_uppercase(),
            subtitle,
            icon: EntityType::Vehicle.icon(),
            href,
            score: MatchType::Prefix.base_score(),
            match_reason: Some(match_type.to_string()),
            deep_paths,
            context_hint: None,
        }
    }
}

impl From<PassRow> for SearchResult {
    fn from(row: PassRow) -> Self {
        let match_type = row.match_type.as_deref().unwrap_or("prefix");
        let subtitle = match &row.unit_label {
            Some(unit) => Some(format!("{} - Unit {}", row.category, unit)),
            None => Some(row.category.clone()),
        };
        let href = format!("/parking/passes/{}", row.id);
        let deep_paths = super::deep_paths::get_deep_paths(EntityType::Pass);

        SearchResult {
            id: row.id,
            entity_type: EntityType::Pass,
            title: format!("Pass {}", row.pass_code),
            subtitle,
            icon: EntityType::Pass.icon(),
            href,
            score: MatchType::Prefix.base_score(),
            match_reason: Some(match_type.to_string()),
            deep_paths,
            context_hint: None,
        }
    }
}

#[derive(Debug, FromRow)]
pub struct LeaseRow {
    pub id: String,
    pub unit_label: String,
    pub status: String,
    pub lease_start: chrono::NaiveDate,
    pub lease_end: chrono::NaiveDate,
    pub primary_resident: Option<String>,
    pub match_type: Option<String>,
}

impl From<LeaseRow> for SearchResult {
    fn from(row: LeaseRow) -> Self {
        let match_type = row.match_type.as_deref().unwrap_or("contains");
        let status_display = row.status.replace('_', " ");
        let subtitle = match &row.primary_resident {
            Some(name) => Some(format!("{} - {}", status_display, name)),
            None => Some(status_display),
        };
        let href = format!("/leasing/leases/{}", row.id);
        let deep_paths = super::deep_paths::get_deep_paths(EntityType::Lease);

        SearchResult {
            id: row.id,
            entity_type: EntityType::Lease,
            title: format!("Lease - Unit {}", row.unit_label),
            subtitle,
            icon: EntityType::Lease.icon(),
            href,
            score: MatchType::Contains.base_score(),
            match_reason: Some(match_type.to_string()),
            deep_paths,
            context_hint: None,
        }
    }
}

#[derive(Debug, FromRow)]
pub struct TeamMemberRow {
    pub id: String,
    pub name: Option<String>,
    pub email: String,
    pub role: String,
    pub match_type: Option<String>,
}

impl From<TeamMemberRow> for SearchResult {
    fn from(row: TeamMemberRow) -> Self {
        let match_type = row.match_type.as_deref().unwrap_or("prefix");
        let title = row.name.unwrap_or_else(|| row.email.clone());
        let role_display = row.role.replace('_', " ");
        let subtitle = Some(role_display);
        let href = format!("/settings/team/{}", row.id);
        let deep_paths = super::deep_paths::get_deep_paths(EntityType::TeamMember);

        SearchResult {
            id: row.id,
            entity_type: EntityType::TeamMember,
            title,
            subtitle,
            icon: EntityType::TeamMember.icon(),
            href,
            score: MatchType::Prefix.base_score(),
            match_reason: Some(match_type.to_string()),
            deep_paths,
            context_hint: None,
        }
    }
}
