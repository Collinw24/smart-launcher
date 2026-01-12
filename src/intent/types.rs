//! Intent types and structures.
//!
//! Defines the vocabulary of user intents that the launcher can recognize.

use serde::{Deserialize, Serialize};

use crate::search::EntityType;

/// A recognized user intent with confidence score.
#[derive(Debug, Clone)]
pub struct IntentMatch {
    pub intent: Intent,
    pub confidence: f32,
    pub remaining_query: String,
}

impl IntentMatch {
    pub fn new(intent: Intent, confidence: f32, remaining: impl Into<String>) -> Self {
        Self {
            intent,
            confidence,
            remaining_query: remaining.into(),
        }
    }

    pub fn search(remaining: impl Into<String>) -> Self {
        Self::new(Intent::Search(SearchIntent::default()), 1.0, remaining)
    }
}

/// The primary intent types the launcher recognizes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Intent {
    /// User wants to find/view something
    Search(SearchIntent),

    /// User wants to create something new
    Create(CreateIntent),

    /// User wants to perform an action on an entity
    Action(ActionIntent),

    /// User wants to navigate somewhere
    Navigate(NavigateIntent),

    /// User needs help
    Help,

    /// Fallback - treat as raw search query
    Unknown,
}

/// Search intent with optional type hint and filters.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SearchIntent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_type: Option<EntityType>,

    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub filters: Vec<SearchFilter>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub entity_hint: Option<String>,
}

impl SearchIntent {
    pub fn typed(entity_type: EntityType) -> Self {
        Self {
            entity_type: Some(entity_type),
            ..Default::default()
        }
    }

    pub fn with_filter(mut self, filter: SearchFilter) -> Self {
        self.filters.push(filter);
        self
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.entity_hint = Some(hint.into());
        self
    }
}

/// Filters that can be applied to search.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "field", rename_all = "snake_case")]
pub enum SearchFilter {
    Status { value: String },
    Type { value: String },
    Recent,
    Overdue,
}

/// Create intent - user wants to make something new.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreateIntent {
    pub entity_type: EntityType,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefill: Option<serde_json::Value>,
}

impl CreateIntent {
    pub fn new(entity_type: EntityType) -> Self {
        Self {
            entity_type,
            prefill: None,
        }
    }
}

/// Action intent - user wants to do something to an entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionIntent {
    pub action: String,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_hint: Option<String>,

    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<String>,
}

impl ActionIntent {
    pub fn new(action: impl Into<String>) -> Self {
        Self {
            action: action.into(),
            target_hint: None,
            payload: None,
        }
    }

    pub fn with_target(mut self, target: impl Into<String>) -> Self {
        self.target_hint = Some(target.into());
        self
    }

    pub fn with_payload(mut self, payload: impl Into<String>) -> Self {
        self.payload = Some(payload.into());
        self
    }
}

/// Navigate intent - user wants to go somewhere.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NavigateIntent {
    pub destination: NavigationDestination,
}

/// Known navigation destinations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NavigationDestination {
    Dashboard,
    Settings,
    Units,
    Residents,
    Parking,
    Leasing,
    Team,
    Reports,
    Custom(String),
}

impl NavigateIntent {
    pub fn to(destination: NavigationDestination) -> Self {
        Self { destination }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_intent_builder() {
        let intent = SearchIntent::typed(EntityType::Unit)
            .with_filter(SearchFilter::Status {
                value: "vacant".to_string(),
            })
            .with_hint("101");

        assert_eq!(intent.entity_type, Some(EntityType::Unit));
        assert_eq!(intent.filters.len(), 1);
        assert_eq!(intent.entity_hint, Some("101".to_string()));
    }

    #[test]
    fn test_intent_serialization() {
        let intent = Intent::Search(SearchIntent::typed(EntityType::Person));
        let json = serde_json::to_string(&intent).unwrap();
        assert!(json.contains("search"));
        assert!(json.contains("person"));
    }
}
