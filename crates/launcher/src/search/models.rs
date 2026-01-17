//! Search models and types.
//!
//! This module provides generic search types that work with any entity type.
//! Entity types are represented as strings, allowing platform-specific
//! implementations to define their own entity types.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Entity type configuration.
/// Allows platforms to define their own entity types with icons and paths.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityTypeConfig {
    pub id: String,
    pub icon: String,
    pub base_path: String,
    pub display_name: String,
}

/// A deep path into an entity - a specific tab, action, or view.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeepPath {
    /// Display label (e.g., "Vehicles", "Issue Pass")
    pub label: String,
    /// Icon name
    pub icon: String,
    /// Path suffix to append to entity href (e.g., "?tab=vehicles")
    pub path: String,
    /// Whether this is an action (opens modal) vs navigation
    #[serde(default)]
    pub is_action: bool,
    /// Action type if is_action is true (e.g., "issue_guest_pass")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
}

/// A single search result.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub id: String,
    #[serde(rename = "type")]
    pub entity_type: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub icon: String,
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
    /// Additional metadata for platform-specific needs
    #[serde(skip_serializing_if = "HashMap::is_empty", default)]
    pub metadata: HashMap<String, serde_json::Value>,
}

impl SearchResult {
    /// Create a new search result with required fields.
    pub fn new(
        id: impl Into<String>,
        entity_type: impl Into<String>,
        title: impl Into<String>,
        href: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            entity_type: entity_type.into(),
            title: title.into(),
            subtitle: None,
            icon: "file".into(),
            href: href.into(),
            score: 0.5,
            match_reason: None,
            deep_paths: vec![],
            context_hint: None,
            metadata: HashMap::new(),
        }
    }

    /// Builder method to set subtitle.
    pub fn with_subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Builder method to set icon.
    pub fn with_icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = icon.into();
        self
    }

    /// Builder method to set score.
    pub fn with_score(mut self, score: f64) -> Self {
        self.score = score;
        self
    }

    /// Builder method to set match reason.
    pub fn with_match_reason(mut self, reason: impl Into<String>) -> Self {
        self.match_reason = Some(reason.into());
        self
    }

    /// Builder method to add deep paths.
    pub fn with_deep_paths(mut self, paths: Vec<DeepPath>) -> Self {
        self.deep_paths = paths;
        self
    }

    /// Builder method to set context hint.
    pub fn with_context_hint(mut self, hint: impl Into<String>) -> Self {
        self.context_hint = Some(hint.into());
        self
    }

    /// Builder method to add metadata.
    pub fn with_metadata(mut self, key: impl Into<String>, value: serde_json::Value) -> Self {
        self.metadata.insert(key.into(), value);
        self
    }
}

/// Match type for ranking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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

impl Default for MatchType {
    fn default() -> Self {
        MatchType::Prefix
    }
}

/// Search request parameters.
#[derive(Debug, Deserialize)]
pub struct SearchParams {
    pub q: String,
    /// Scope ID (e.g., property_id, org_id, tenant_id)
    #[serde(alias = "property_id", alias = "org_id", alias = "tenant_id")]
    pub scope_id: String,
    /// Filter by entity types
    #[serde(default)]
    pub types: Option<Vec<String>>,
    /// Maximum results per provider
    #[serde(default = "default_limit")]
    pub limit: i32,
}

fn default_limit() -> i32 {
    5
}

/// Search response metadata.
#[derive(Debug, Serialize, Deserialize)]
pub struct SearchMeta {
    pub query: String,
    pub duration_ms: u64,
    pub total: usize,
    pub personalized: bool,
}

/// Action context when query includes an action (e.g., "204 /note Leaking faucet").
#[derive(Debug, Clone, Serialize, Deserialize)]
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
    #[serde(alias = "property_id", alias = "org_id", alias = "tenant_id")]
    pub scope_id: String,
}

/// Zero-state suggestions response.
#[derive(Debug, Serialize)]
pub struct SuggestionsResponse {
    pub recent: Vec<SearchResult>,
    pub suggested: Vec<SearchResult>,
    pub quick_actions: Vec<super::super::commands::LauncherCommand>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_result_builder() {
        let result = SearchResult::new("123", "product", "Widget", "/products/123")
            .with_subtitle("A great widget")
            .with_icon("package")
            .with_score(0.95)
            .with_match_reason("exact");

        assert_eq!(result.id, "123");
        assert_eq!(result.entity_type, "product");
        assert_eq!(result.title, "Widget");
        assert_eq!(result.subtitle, Some("A great widget".to_string()));
        assert_eq!(result.icon, "package");
        assert_eq!(result.score, 0.95);
    }

    #[test]
    fn test_match_type_scores() {
        assert_eq!(MatchType::Exact.base_score(), 1.0);
        assert_eq!(MatchType::Prefix.base_score(), 0.9);
        assert_eq!(MatchType::Contains.base_score(), 0.7);
        assert_eq!(MatchType::Fuzzy.base_score(), 0.5);
    }
}
