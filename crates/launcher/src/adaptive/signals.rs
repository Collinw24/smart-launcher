//! Adaptive signal data structures.

use std::collections::HashMap;

/// Per-user adaptive signals stored in Redis.
#[derive(Debug, Clone, Default)]
pub struct AdaptiveUserSignals {
    pub type_biases: HashMap<String, f64>,
    pub sequence_counts: HashMap<String, i64>,
}

/// Per-role aggregated weights computed by background job.
#[derive(Debug, Clone, Default)]
pub struct RoleWeights {
    pub entity_weights: HashMap<String, f64>,
}

/// Property-wide trending items from Redis sorted set.
#[derive(Debug, Clone, Default)]
pub struct PropertyTrending {
    pub items: Vec<(String, f64)>,
}

/// Combined adaptive context for ranking.
#[derive(Debug, Clone, Default)]
pub struct AdaptiveContext {
    pub user_signals: AdaptiveUserSignals,
    pub role_weights: RoleWeights,
    pub property_trending: PropertyTrending,
    pub predicted_next_type: Option<String>,
}

impl AdaptiveContext {
    pub fn user_bias(&self, entity_type: &str) -> f64 {
        self.user_signals
            .type_biases
            .get(entity_type)
            .copied()
            .unwrap_or(0.0)
    }

    pub fn role_weight(&self, entity_type: &str) -> f64 {
        self.role_weights
            .entity_weights
            .get(entity_type)
            .copied()
            .unwrap_or(0.0)
    }

    pub fn trending_score(&self, entity_type: &str, entity_id: &str) -> f64 {
        let key = format!("{}:{}", entity_type, entity_id);
        self.property_trending
            .items
            .iter()
            .find(|(k, _)| k == &key)
            .map(|(_, score)| *score)
            .unwrap_or(0.0)
    }

    pub fn matches_prediction(&self, entity_type: &str) -> bool {
        self.predicted_next_type
            .as_ref()
            .map(|t| t == entity_type)
            .unwrap_or(false)
    }
}
