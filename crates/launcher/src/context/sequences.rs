//! Sequence pattern learning for predictive search.
//!
//! Tracks common sequences of actions to predict what users will do next.
//! Examples:
//! - Person → Order → Document (customer order flow)
//! - Product → Order → Invoice (sales flow)
//! - User → Settings → Document (configuration flow)

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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
        *self
            .transitions
            .entry(from_type.to_string())
            .or_default()
            .entry(to_type.to_string())
            .or_insert(0) += 1;

        *self.total_from.entry(from_type.to_string()).or_insert(0) += 1;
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

        patterns.sort_by(|a, b| {
            b.confidence
                .partial_cmp(&a.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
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
            from_type: "person".to_string(),
            to_type: "order".to_string(),
            count: 100,
            confidence: 0.45,
        },
        SequencePattern {
            from_type: "person".to_string(),
            to_type: "document".to_string(),
            count: 80,
            confidence: 0.35,
        },
        SequencePattern {
            from_type: "product".to_string(),
            to_type: "order".to_string(),
            count: 90,
            confidence: 0.50,
        },
        SequencePattern {
            from_type: "order".to_string(),
            to_type: "person".to_string(),
            count: 70,
            confidence: 0.40,
        },
        SequencePattern {
            from_type: "order".to_string(),
            to_type: "document".to_string(),
            count: 60,
            confidence: 0.35,
        },
    ]
}

pub fn predict_next_entity_type(current_type: &str) -> Option<(String, f64)> {
    let patterns = get_default_patterns();

    patterns
        .iter()
        .filter(|p| p.from_type == current_type)
        .max_by(|a, b| {
            a.confidence
                .partial_cmp(&b.confidence)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .map(|p| (p.to_type.clone(), p.confidence))
}

pub fn get_sequence_boost(current_type: &str, candidate_type: &str) -> f64 {
    let patterns = get_default_patterns();

    patterns
        .iter()
        .find(|p| p.from_type == current_type && p.to_type == candidate_type)
        .map(|p| p.confidence * 0.3)
        .unwrap_or(0.0)
}

pub fn get_deep_path_predictions(current_type: &str) -> Vec<(&'static str, &'static str, f64)> {
    match current_type {
        "person" => vec![
            ("Orders", "?tab=orders", 0.45),
            ("Documents", "?tab=documents", 0.35),
            ("Activity", "?tab=activity", 0.20),
        ],
        "product" => vec![
            ("Details", "?tab=details", 0.40),
            ("Inventory", "?tab=inventory", 0.35),
            ("Orders", "?tab=orders", 0.25),
        ],
        "order" => vec![
            ("Items", "?tab=items", 0.50),
            ("History", "?tab=history", 0.30),
            ("Documents", "?tab=documents", 0.20),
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
        learner.record_transition("person", "order");
        learner.record_transition("person", "order");
        learner.record_transition("person", "document");

        let predictions = learner.get_predictions("person", 0.0);
        assert_eq!(predictions.len(), 2);

        let first = &predictions[0];
        assert_eq!(first.to_type, "order");
        assert!((first.confidence - 0.666).abs() < 0.01);
    }

    #[test]
    fn test_predict_next() {
        let prediction = predict_next_entity_type("product");
        assert!(prediction.is_some());

        let (entity_type, confidence) = prediction.unwrap();
        assert_eq!(entity_type, "order");
        assert!(confidence >= 0.4);
    }

    #[test]
    fn test_sequence_boost() {
        let boost = get_sequence_boost("product", "order");
        assert!(boost > 0.0);

        let no_boost = get_sequence_boost("setting", "product");
        assert_eq!(no_boost, 0.0);
    }
}
