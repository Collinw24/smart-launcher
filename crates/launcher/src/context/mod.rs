//! Session context tracking for smart search.
//!
//! Tracks user behavior within a session to provide contextual suggestions
//! and predict what the user might need next.

pub mod sequences;
pub mod temporal;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub use sequences::*;
pub use temporal::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionContext {
    pub user_id: String,
    pub scope_id: String,
    pub started_at: DateTime<Utc>,
    pub entity_accesses: Vec<EntityAccess>,
    pub search_history: Vec<SearchEntry>,
    pub action_history: Vec<ActionEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityAccess {
    pub entity_type: String,
    pub entity_id: String,
    pub accessed_at: DateTime<Utc>,
    pub time_spent_ms: Option<u64>,
    pub came_from: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchEntry {
    pub query: String,
    pub results_count: usize,
    pub selected_id: Option<String>,
    pub selected_type: Option<String>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionEntry {
    pub action: String,
    pub entity_type: Option<String>,
    pub entity_id: Option<String>,
    pub timestamp: DateTime<Utc>,
}

impl SessionContext {
    pub fn new(user_id: String, scope_id: String) -> Self {
        Self {
            user_id,
            scope_id,
            started_at: Utc::now(),
            entity_accesses: vec![],
            search_history: vec![],
            action_history: vec![],
        }
    }

    pub fn record_entity_access(
        &mut self,
        entity_type: &str,
        entity_id: &str,
        came_from: Option<&str>,
    ) {
        self.entity_accesses.push(EntityAccess {
            entity_type: entity_type.to_string(),
            entity_id: entity_id.to_string(),
            accessed_at: Utc::now(),
            time_spent_ms: None,
            came_from: came_from.map(|s| s.to_string()),
        });
    }

    pub fn record_search(
        &mut self,
        query: &str,
        results_count: usize,
        selected: Option<(&str, &str)>,
    ) {
        self.search_history.push(SearchEntry {
            query: query.to_string(),
            results_count,
            selected_id: selected.map(|(id, _)| id.to_string()),
            selected_type: selected.map(|(_, t)| t.to_string()),
            timestamp: Utc::now(),
        });
    }

    pub fn record_action(
        &mut self,
        action: &str,
        entity_type: Option<&str>,
        entity_id: Option<&str>,
    ) {
        self.action_history.push(ActionEntry {
            action: action.to_string(),
            entity_type: entity_type.map(|s| s.to_string()),
            entity_id: entity_id.map(|s| s.to_string()),
            timestamp: Utc::now(),
        });
    }

    pub fn get_recent_entity_types(&self, limit: usize) -> Vec<&str> {
        self.entity_accesses
            .iter()
            .rev()
            .take(limit)
            .map(|a| a.entity_type.as_str())
            .collect()
    }

    pub fn get_current_focus(&self) -> Option<(&str, &str)> {
        self.entity_accesses
            .last()
            .map(|a| (a.entity_type.as_str(), a.entity_id.as_str()))
    }

    pub fn detect_workflow_pattern(&self) -> Option<WorkflowPattern> {
        let recent = &self.entity_accesses;
        if recent.len() < 2 {
            return None;
        }

        let types: Vec<&str> = recent
            .iter()
            .rev()
            .take(5)
            .map(|a| a.entity_type.as_str())
            .collect();

        if types.iter().filter(|t| **t == "unit").count() >= 2 {
            return Some(WorkflowPattern::EntityBrowsing);
        }

        if types.iter().any(|t| *t == "product") && types.iter().any(|t| *t == "order") {
            return Some(WorkflowPattern::OrderManagement);
        }

        if types.iter().any(|t| *t == "person") && types.iter().any(|t| *t == "document") {
            return Some(WorkflowPattern::CustomerLookup);
        }

        None
    }

    pub fn suggest_next_action(&self) -> Option<SuggestedAction> {
        let pattern = self.detect_workflow_pattern();

        match pattern {
            Some(WorkflowPattern::OrderManagement) => {
                if let Some(last) = self.entity_accesses.last() {
                    if last.entity_type == "product" {
                        return Some(SuggestedAction {
                            action: "create_order".to_string(),
                            label: "Create order for this product".to_string(),
                            context: "Based on your current workflow".to_string(),
                        });
                    }
                }
            }
            Some(WorkflowPattern::CustomerLookup) => {
                return Some(SuggestedAction {
                    action: "view_orders".to_string(),
                    label: "View orders".to_string(),
                    context: "Common next step".to_string(),
                });
            }
            _ => {}
        }

        None
    }

    pub fn get_entity_type_frequency(&self) -> HashMap<String, usize> {
        let mut freq = HashMap::new();
        for access in &self.entity_accesses {
            *freq.entry(access.entity_type.clone()).or_insert(0) += 1;
        }
        freq
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowPattern {
    EntityBrowsing,
    OrderManagement,
    CustomerLookup,
    DataEntry,
    Review,
}

#[derive(Debug, Clone, Serialize)]
pub struct SuggestedAction {
    pub action: String,
    pub label: String,
    pub context: String,
}

pub fn boost_score_by_context(entity_type: &str, entity_id: &str, session: &SessionContext) -> f64 {
    let mut boost = 0.0;

    if let Some((current_type, _current_id)) = session.get_current_focus() {
        if current_type == "person" && entity_type == "order" {
            boost += 0.15;
        }
        if current_type == "product" && entity_type == "order" {
            boost += 0.15;
        }
    }

    let freq = session.get_entity_type_frequency();
    if let Some(&count) = freq.get(entity_type) {
        boost += (count as f64 * 0.05).min(0.2);
    }

    let recent_ids: Vec<&str> = session
        .entity_accesses
        .iter()
        .rev()
        .take(10)
        .map(|a| a.entity_id.as_str())
        .collect();

    if recent_ids.contains(&entity_id) {
        boost += 0.1;
    }

    boost
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_workflow_detection() {
        let mut ctx = SessionContext::new("user1".to_string(), "scope1".to_string());
        ctx.record_entity_access("product", "p1", None);
        ctx.record_entity_access("order", "o1", None);

        assert_eq!(
            ctx.detect_workflow_pattern(),
            Some(WorkflowPattern::OrderManagement)
        );
    }

    #[test]
    fn test_recent_entity_types() {
        let mut ctx = SessionContext::new("user1".to_string(), "scope1".to_string());
        ctx.record_entity_access("unit", "u1", None);
        ctx.record_entity_access("person", "p1", None);
        ctx.record_entity_access("product", "pr1", None);

        let recent = ctx.get_recent_entity_types(2);
        assert_eq!(recent, vec!["product", "person"]);
    }
}
