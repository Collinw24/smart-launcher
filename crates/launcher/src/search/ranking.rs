//! Smart ranking algorithm for search results.
//!
//! Combines multiple signals to rank results by relevance:
//! - Frecency: Firefox/VS Code-style combined recency+frequency
//! - Trending: Items popular across the scope
//! - Role relevance: Items matching user's role
//! - Text match quality: How well the query matches
//! - Session context: What the user is currently working on
//! - Temporal patterns: Time-of-day, day-of-week relevance

use std::collections::HashMap;

use super::models::{MatchType, SearchResult};
use crate::context::{get_temporal_entity_boost, SessionContext, TemporalContext};

/// User behavior signals from the database.
#[derive(Debug, Clone, Default)]
pub struct UserSignals {
    /// Access history keyed by "entity_type:entity_id" -> list of seconds ago
    pub access_history: HashMap<String, Vec<i64>>,
    /// Pre-computed frecency scores (optional, for caching)
    pub frecency: HashMap<String, f64>,
}

impl UserSignals {
    /// Compute frecency score for an entity based on access history.
    /// Uses Firefox-style half-life decay: recent accesses weight more heavily.
    pub fn frecency_for(&self, entity_type: &str, entity_id: &str) -> f64 {
        let key = format!("{}:{}", entity_type, entity_id);

        // Check pre-computed first
        if let Some(&score) = self.frecency.get(&key) {
            return score;
        }

        // Compute from access history
        let Some(accesses) = self.access_history.get(&key) else {
            return 0.0;
        };

        // Firefox-style frecency: sum of decayed access scores
        // Half-life of 7 days (604800 seconds)
        const HALF_LIFE: f64 = 604800.0;

        accesses
            .iter()
            .map(|&seconds_ago| {
                let decay = (-0.693 * (seconds_ago as f64) / HALF_LIFE).exp();
                decay
            })
            .sum()
    }
}

/// Property-wide signals from the database.
#[derive(Debug, Clone, Default)]
pub struct PropertySignals {
    /// Trending entities: (entity_id, entity_type, unique_user_count)
    pub trending: HashMap<String, f64>,
}

/// Ranking weights for different signals.
#[derive(Debug, Clone, Copy)]
pub struct RankingWeights {
    pub frecency: f64,
    pub trending: f64,
    pub role_relevance: f64,
    pub text_match: f64,
    pub session_context: f64,
    pub temporal: f64,
}

impl Default for RankingWeights {
    fn default() -> Self {
        Self {
            frecency: 0.40,
            trending: 0.08,
            role_relevance: 0.12,
            text_match: 0.25,
            session_context: 0.10,
            temporal: 0.05,
        }
    }
}

/// User role for role-based ranking boosts.
#[derive(Debug, Clone, PartialEq)]
pub struct UserRole {
    pub role: String,
    pub entity_preferences: HashMap<String, f64>,
}

impl UserRole {
    pub fn new(role: &str) -> Self {
        Self {
            role: role.to_string(),
            entity_preferences: HashMap::new(),
        }
    }

    pub fn with_preference(mut self, entity_type: &str, weight: f64) -> Self {
        self.entity_preferences
            .insert(entity_type.to_string(), weight);
        self
    }

    pub fn entity_boost(&self, entity_type: &str) -> f64 {
        *self.entity_preferences.get(entity_type).unwrap_or(&0.5)
    }
}

impl Default for UserRole {
    fn default() -> Self {
        Self::new("user")
    }
}

/// Context for ranking decisions.
#[derive(Debug, Clone)]
pub struct RankingContext {
    pub user_role: UserRole,
    pub frecency_scores: HashMap<String, f64>,
    pub trending_ids: HashMap<String, f64>,
    pub session: Option<SessionContext>,
    pub temporal: TemporalContext,
}

impl Default for RankingContext {
    fn default() -> Self {
        Self {
            user_role: UserRole::default(),
            frecency_scores: HashMap::new(),
            trending_ids: HashMap::new(),
            session: None,
            temporal: TemporalContext::default(),
        }
    }
}

impl RankingContext {
    pub fn new(role: &str) -> Self {
        Self {
            user_role: UserRole::new(role),
            ..Default::default()
        }
    }

    pub fn with_frecency(mut self, scores: HashMap<String, f64>) -> Self {
        self.frecency_scores = scores;
        self
    }

    pub fn with_trending(mut self, trending: HashMap<String, f64>) -> Self {
        self.trending_ids = trending;
        self
    }

    pub fn with_session(mut self, session: SessionContext) -> Self {
        self.session = Some(session);
        self
    }
}

/// Apply ranking to search results using all available signals.
pub fn apply_ranking(
    results: Vec<SearchResult>,
    context: &RankingContext,
    weights: &RankingWeights,
) -> Vec<SearchResult> {
    let mut ranked: Vec<_> = results
        .into_iter()
        .map(|mut r| {
            let score = calculate_score(&r, context, weights);
            r.score = score;
            r
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    ranked
}

fn calculate_score(
    result: &SearchResult,
    context: &RankingContext,
    weights: &RankingWeights,
) -> f64 {
    let mut score = 0.0;

    // Frecency signal
    if let Some(&frecency) = context.frecency_scores.get(&result.id) {
        score += frecency * weights.frecency;
    }

    // Trending signal
    if let Some(&trend) = context.trending_ids.get(&result.id) {
        score += trend * weights.trending;
    }

    // Role relevance
    let role_boost = context.user_role.entity_boost(&result.entity_type);
    score += role_boost * weights.role_relevance;

    // Text match quality
    let match_boost = match result.match_reason.as_deref() {
        Some("prefix") => 1.0,
        Some("exact") => 1.0,
        Some("contains") => 0.7,
        Some("fuzzy") => 0.4,
        Some("tantivy") => 0.6,
        _ => 0.5,
    };
    score += match_boost * weights.text_match;

    // Session context
    if let Some(ref session) = context.session {
        let session_boost =
            crate::context::boost_score_by_context(&result.entity_type, &result.id, session);
        score += session_boost * weights.session_context;
    }

    // Temporal patterns
    let temporal_boost = get_temporal_entity_boost(
        &result.entity_type,
        &context.temporal,
        Some(&context.user_role.role),
    );
    score += temporal_boost * weights.temporal;

    score
}

/// Quick ranking for just frecency + text match (fast path).
pub fn quick_rank(
    results: Vec<SearchResult>,
    frecency: &HashMap<String, f64>,
) -> Vec<SearchResult> {
    let mut ranked: Vec<_> = results
        .into_iter()
        .map(|mut r| {
            let frecency_boost = frecency.get(&r.id).copied().unwrap_or(0.0);
            let match_boost = match r.match_reason.as_deref() {
                Some("prefix") => 1.0,
                Some("exact") => 1.0,
                Some("contains") => 0.7,
                _ => 0.5,
            };
            r.score = frecency_boost * 0.6 + match_boost * 0.4;
            r
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    ranked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_result(id: &str, entity_type: &str) -> SearchResult {
        SearchResult {
            id: id.to_string(),
            entity_type: entity_type.to_string(),
            title: "Test".to_string(),
            subtitle: None,
            icon: "file".to_string(),
            href: "/test".to_string(),
            score: 0.0,
            match_reason: Some("prefix".to_string()),
            deep_paths: vec![],
            context_hint: None,
            metadata: HashMap::new(),
        }
    }

    #[test]
    fn test_frecency_ranking() {
        let results = vec![make_result("a", "product"), make_result("b", "product")];

        let mut frecency = HashMap::new();
        frecency.insert("b".to_string(), 1.0);

        let ranked = quick_rank(results, &frecency);
        assert_eq!(ranked[0].id, "b");
    }

    #[test]
    fn test_role_boost() {
        let role = UserRole::new("admin")
            .with_preference("order", 1.0)
            .with_preference("product", 0.3);

        assert_eq!(role.entity_boost("order"), 1.0);
        assert_eq!(role.entity_boost("product"), 0.3);
        assert_eq!(role.entity_boost("unknown"), 0.5);
    }

    #[test]
    fn test_full_ranking() {
        let results = vec![make_result("a", "person"), make_result("b", "order")];

        let context = RankingContext::new("admin");
        let weights = RankingWeights::default();

        let ranked = apply_ranking(results, &context, &weights);
        assert_eq!(ranked.len(), 2);
        assert!(ranked[0].score > 0.0);
    }
}
