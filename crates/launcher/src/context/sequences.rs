//! Sequence pattern learning for predictive search.
//!
//! Tracks common sequences of actions to predict what users will do next.
//! Examples:
//! - Unit → Person → Vehicle (resident lookup flow)
//! - Vehicle → Pass → GuestPass (parking management flow)
//! - Person → Unit → Vehicles (resident check flow)

use std::collections::HashMap;
use serde::{Deserialize, Serialize};

use crate::search::EntityType;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SequencePattern {
    pub from_type: String,
    pub to_type: String,
    pub count: u32,
    pub confidence: f64,
}

#[derive(Debug, Clone, Default)]
pub struct SequenceLearner {
    transitions: HashMap<String, HashMap<String, u32>>,
    total_from: HashMap<String, u32>,
}

impl SequenceLearner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_transition(&mut self, from_type: &str, to_type: &str) {
        *self.transitions
            .entry(from_type.to_string())
            .or_default()
            .entry(to_type.to_string())
            .or_insert(0) += 1;

        *self.total_from
            .entry(from_type.to_string())
            .or_insert(0) += 1;
    }

    pub fn get_predictions(&self, from_type: &str, min_confidence: f64) -> Vec<SequencePattern> {
        let Some(to_types) = self.transitions.get(from_type) else {
            return vec![];
        };

        let total = self.total_from.get(from_type).copied().unwrap_or(1) as f64;

        let mut patterns: Vec<_> = to_types
            .iter()
            .map(|(to_type, count)| {
                let confidence = *count as f64 / total;
                SequencePattern {
                    from_type: from_type.to_string(),
                    to_type: to_type.clone(),
                    count: *count,
                    confidence,
                }
            })
            .filter(|p| p.confidence >= min_confidence)
            .collect();

        patterns.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap_or(std::cmp::Ordering::Equal));
        patterns
    }

    pub fn predict_next(&self, from_type: &str) -> Option<String> {
        self.get_predictions(from_type, 0.2)
            .first()
            .map(|p| p.to_type.clone())
    }
}

pub fn get_default_patterns() -> Vec<SequencePattern> {
    vec![
        SequencePattern {
            from_type: "unit".to_string(),
            to_type: "person".to_string(),
            count: 100,
            confidence: 0.45,
        },
        SequencePattern {
            from_type: "unit".to_string(),
            to_type: "vehicle".to_string(),
            count: 80,
            confidence: 0.35,
        },
        SequencePattern {
            from_type: "person".to_string(),
            to_type: "vehicle".to_string(),
            count: 70,
            confidence: 0.40,
        },
        SequencePattern {
            from_type: "person".to_string(),
            to_type: "unit".to_string(),
            count: 60,
            confidence: 0.35,
        },
        SequencePattern {
            from_type: "vehicle".to_string(),
            to_type: "pass".to_string(),
            count: 90,
            confidence: 0.50,
        },
        SequencePattern {
            from_type: "vehicle".to_string(),
            to_type: "unit".to_string(),
            count: 40,
            confidence: 0.25,
        },
        SequencePattern {
            from_type: "pass".to_string(),
            to_type: "vehicle".to_string(),
            count: 50,
            confidence: 0.30,
        },
        SequencePattern {
            from_type: "pass".to_string(),
            to_type: "unit".to_string(),
            count: 45,
            confidence: 0.28,
        },
    ]
}

pub fn predict_next_entity_type(current_type: EntityType) -> Option<(EntityType, f64)> {
    let current = current_type.as_str();
    let patterns = get_default_patterns();

    patterns
        .iter()
        .filter(|p| p.from_type == current)
        .max_by(|a, b| a.confidence.partial_cmp(&b.confidence).unwrap_or(std::cmp::Ordering::Equal))
        .and_then(|p| {
            let entity_type = match p.to_type.as_str() {
                "unit" => EntityType::Unit,
                "person" => EntityType::Person,
                "vehicle" => EntityType::Vehicle,
                "pass" => EntityType::Pass,
                "guest_pass" => EntityType::GuestPass,
                "setting" => EntityType::Setting,
                _ => return None,
            };
            Some((entity_type, p.confidence))
        })
}

pub fn get_sequence_boost(current_type: EntityType, candidate_type: EntityType) -> f64 {
    let patterns = get_default_patterns();
    let current = current_type.as_str();
    let candidate = candidate_type.as_str();

    patterns
        .iter()
        .find(|p| p.from_type == current && p.to_type == candidate)
        .map(|p| p.confidence * 0.3)
        .unwrap_or(0.0)
}

pub fn get_deep_path_predictions(current_type: EntityType) -> Vec<(&'static str, &'static str, f64)> {
    match current_type {
        EntityType::Unit => vec![
            ("Residents", "?tab=residents", 0.45),
            ("Vehicles", "?tab=vehicles", 0.35),
            ("Guest Passes", "?tab=guests", 0.15),
        ],
        EntityType::Person => vec![
            ("Vehicles", "?tab=vehicles", 0.40),
            ("Passes", "?tab=passes", 0.35),
            ("Activity", "?tab=activity", 0.20),
        ],
        EntityType::Vehicle => vec![
            ("Issue Pass", "#issue-pass", 0.50),
            ("Pass History", "?tab=passes", 0.30),
            ("Violations", "?tab=violations", 0.15),
        ],
        EntityType::Pass => vec![
            ("History", "?tab=history", 0.35),
            ("Vehicle", "?ref=vehicle", 0.30),
            ("Unit", "?ref=unit", 0.25),
        ],
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sequence_learner() {
        let mut learner = SequenceLearner::new();
        learner.record_transition("unit", "person");
        learner.record_transition("unit", "person");
        learner.record_transition("unit", "vehicle");

        let predictions = learner.get_predictions("unit", 0.0);
        assert_eq!(predictions.len(), 2);

        let first = &predictions[0];
        assert_eq!(first.to_type, "person");
        assert!((first.confidence - 0.666).abs() < 0.01);
    }

    #[test]
    fn test_predict_next() {
        let prediction = predict_next_entity_type(EntityType::Vehicle);
        assert!(prediction.is_some());

        let (entity_type, confidence) = prediction.unwrap();
        assert_eq!(entity_type, EntityType::Pass);
        assert!(confidence >= 0.4);
    }

    #[test]
    fn test_sequence_boost() {
        let boost = get_sequence_boost(EntityType::Vehicle, EntityType::Pass);
        assert!(boost > 0.0);

        let no_boost = get_sequence_boost(EntityType::Setting, EntityType::Vehicle);
        assert_eq!(no_boost, 0.0);
    }
}
