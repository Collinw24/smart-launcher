//! Smart ranking algorithm for search results.
//!
//! Combines multiple signals to rank results by relevance:
//! - Frecency: Firefox/VS Code-style combined recency+frequency
//! - Trending: Items popular across the property
//! - Role relevance: Items matching user's role
//! - Text match quality: How well the query matches
//! - Session context: What the user is currently working on
//! - Temporal patterns: Time-of-day, day-of-week relevance

use std::collections::HashMap;

use super::models::{EntityType, MatchType, SearchResult};
use crate::context::{SessionContext, TemporalContext, get_temporal_entity_boost};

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserRole {
    Enforcement,
    Leasing,
    PropertyAdmin,
    Maintenance,
    SuperAdmin,
}

impl UserRole {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "enforcement" | "enforcement_officer" => UserRole::Enforcement,
            "leasing" | "leasing_agent" => UserRole::Leasing,
            "maintenance" | "maintenance_tech" => UserRole::Maintenance,
            "super_admin" | "superadmin" => UserRole::SuperAdmin,
            _ => UserRole::PropertyAdmin,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            UserRole::Enforcement => "enforcement",
            UserRole::Leasing => "leasing",
            UserRole::PropertyAdmin => "property_admin",
            UserRole::Maintenance => "maintenance",
            UserRole::SuperAdmin => "super_admin",
        }
    }

    /// Get relevance boost for entity type based on role.
    pub fn entity_boost(&self, entity_type: EntityType) -> f64 {
        match (self, entity_type) {
            // Enforcement cares most about vehicles and passes
            (UserRole::Enforcement, EntityType::Vehicle) => 1.0,
            (UserRole::Enforcement, EntityType::Pass) => 0.9,
            (UserRole::Enforcement, EntityType::GuestPass) => 0.85,
            (UserRole::Enforcement, EntityType::Person) => 0.5,
            (UserRole::Enforcement, EntityType::Unit) => 0.3,
            (UserRole::Enforcement, EntityType::Setting) => 0.2,
            (UserRole::Enforcement, EntityType::Command) => 0.5,

            // Leasing cares most about people and units
            (UserRole::Leasing, EntityType::Person) => 1.0,
            (UserRole::Leasing, EntityType::Unit) => 0.8,
            (UserRole::Leasing, EntityType::Vehicle) => 0.3,
            (UserRole::Leasing, EntityType::Pass) => 0.4,
            (UserRole::Leasing, EntityType::GuestPass) => 0.4,
            (UserRole::Leasing, EntityType::Setting) => 0.3,
            (UserRole::Leasing, EntityType::Command) => 0.5,

            // Maintenance cares about units
            (UserRole::Maintenance, EntityType::Unit) => 1.0,
            (UserRole::Maintenance, EntityType::Person) => 0.6,
            (UserRole::Maintenance, EntityType::Vehicle) => 0.2,
            (UserRole::Maintenance, EntityType::Pass) => 0.2,
            (UserRole::Maintenance, EntityType::GuestPass) => 0.2,
            (UserRole::Maintenance, EntityType::Setting) => 0.2,
            (UserRole::Maintenance, EntityType::Command) => 0.5,

            // Admin and SuperAdmin - settings are important
            (UserRole::PropertyAdmin, EntityType::Unit) => 0.7,
            (UserRole::PropertyAdmin, EntityType::Person) => 0.8,
            (UserRole::PropertyAdmin, EntityType::Vehicle) => 0.6,
            (UserRole::PropertyAdmin, EntityType::Pass) => 0.7,
            (UserRole::PropertyAdmin, EntityType::GuestPass) => 0.7,
            (UserRole::PropertyAdmin, EntityType::Setting) => 0.8,
            (UserRole::PropertyAdmin, EntityType::Command) => 0.6,

            // Leases - leasing agents care most, others care moderately
            (UserRole::Leasing, EntityType::Lease) => 1.0,
            (UserRole::PropertyAdmin, EntityType::Lease) => 0.8,
            (UserRole::Enforcement, EntityType::Lease) => 0.2,
            (UserRole::Maintenance, EntityType::Lease) => 0.2,

            (UserRole::SuperAdmin, EntityType::Setting) => 0.9,
            (UserRole::SuperAdmin, _) => 0.7,
        }
    }
}

/// User signals for personalized ranking using frecency.
#[derive(Debug, Clone, Default)]
pub struct UserSignals {
    /// Access timestamps per entity, keyed by "entity_type:entity_id"
    pub access_history: HashMap<String, Vec<i64>>,
}

impl UserSignals {
    /// Calculate frecency score (0.0 - 1.0) using Firefox/VS Code-style time-bucketed decay.
    ///
    /// Each access contributes points based on how recent it was:
    /// - Last 4 hours: 100 points base
    /// - Last 24 hours: 70 points base
    /// - Last week: 50 points base
    /// - Last month: 30 points base
    /// - Older: 10 points base
    ///
    /// Within each bucket, points decay exponentially with a 1-week half-life.
    /// Multiple accesses compound, rewarding both recency and frequency.
    pub fn frecency_score(&self, entity_id: &str, entity_type: &str) -> f64 {
        let key = format!("{}:{}", entity_type, entity_id);

        match self.access_history.get(&key) {
            None => 0.0,
            Some(times) if times.is_empty() => 0.0,
            Some(times) => calculate_frecency(times),
        }
    }
}

/// Calculate frecency score from access timestamps.
/// Returns a normalized score between 0.0 and 1.0.
fn calculate_frecency(access_times: &[i64]) -> f64 {
    let mut score = 0.0;

    for &seconds_ago in access_times {
        let hours = seconds_ago as f64 / 3600.0;

        let base_points = match hours {
            h if h < 4.0 => 100.0,
            h if h < 24.0 => 70.0,
            h if h < 168.0 => 50.0,
            h if h < 720.0 => 30.0,
            _ => 10.0,
        };

        let decay = (-hours / 168.0).exp();
        score += base_points * decay;
    }

    (score / 1000.0).min(1.0)
}

/// Property-wide signals for trending items.
#[derive(Debug, Clone, Default)]
pub struct PropertySignals {
    /// Trending items: (entity_id, entity_type, unique_user_count)
    pub trending: Vec<(String, String, i64)>,
}

impl PropertySignals {
    /// Calculate trending score (0.0 - 1.0).
    /// Capped at 5 unique users = 1.0.
    pub fn trending_score(&self, entity_id: &str, entity_type: &str) -> f64 {
        self.trending
            .iter()
            .find(|(id, et, _)| id == entity_id && et == entity_type)
            .map(|(_, _, count)| (*count as f64 / 5.0).min(1.0))
            .unwrap_or(0.0)
    }
}

/// Apply smart ranking to search results.
pub fn apply_ranking(
    results: &mut [SearchResult],
    user_signals: &UserSignals,
    property_signals: &PropertySignals,
    user_role: UserRole,
    weights: RankingWeights,
) {
    let temporal_ctx = TemporalContext::now();
    let role_str = user_role.as_str();

    for result in results.iter_mut() {
        let entity_type_str = result.entity_type.as_str();

        let frecency = user_signals.frecency_score(&result.id, entity_type_str);
        let trending = property_signals.trending_score(&result.id, entity_type_str);
        let role_boost = user_role.entity_boost(result.entity_type);

        let text_match = match result.match_reason.as_deref() {
            Some("exact") => MatchType::Exact.base_score(),
            Some("prefix") => MatchType::Prefix.base_score(),
            Some("contains") => MatchType::Contains.base_score(),
            Some("fuzzy") => MatchType::Fuzzy.base_score(),
            _ => 0.5,
        };

        let temporal = get_temporal_entity_boost(result.entity_type, &temporal_ctx, Some(role_str));

        result.score = weights.frecency * frecency
            + weights.trending * trending
            + weights.role_relevance * role_boost
            + weights.text_match * text_match
            + weights.temporal * temporal;

        if frecency > 0.3 {
            result.match_reason = Some("frecent".to_string());
        } else if trending > 0.5 {
            result.match_reason = Some("trending".to_string());
        } else if temporal > 0.1 {
            result.match_reason = Some("timely".to_string());
        }
    }

    results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
}

/// Apply smart ranking with full session context.
pub fn apply_ranking_with_context(
    results: &mut [SearchResult],
    user_signals: &UserSignals,
    property_signals: &PropertySignals,
    user_role: UserRole,
    weights: RankingWeights,
    session: Option<&SessionContext>,
) {
    let temporal_ctx = TemporalContext::now();
    let role_str = user_role.as_str();

    for result in results.iter_mut() {
        let entity_type_str = result.entity_type.as_str();

        let frecency = user_signals.frecency_score(&result.id, entity_type_str);
        let trending = property_signals.trending_score(&result.id, entity_type_str);
        let role_boost = user_role.entity_boost(result.entity_type);

        let text_match = match result.match_reason.as_deref() {
            Some("exact") => MatchType::Exact.base_score(),
            Some("prefix") => MatchType::Prefix.base_score(),
            Some("contains") => MatchType::Contains.base_score(),
            Some("fuzzy") => MatchType::Fuzzy.base_score(),
            _ => 0.5,
        };

        let temporal = get_temporal_entity_boost(result.entity_type, &temporal_ctx, Some(role_str));

        let session_boost = session
            .map(|s| crate::context::boost_score_by_context(result.entity_type, &result.id, s))
            .unwrap_or(0.0);

        result.score = weights.frecency * frecency
            + weights.trending * trending
            + weights.role_relevance * role_boost
            + weights.text_match * text_match
            + weights.temporal * temporal
            + weights.session_context * session_boost;

        if session_boost > 0.1 {
            result.context_hint = Some("Related to current task".to_string());
        } else if temporal > 0.1 {
            result.context_hint = Some("Common at this time".to_string());
        }

        if frecency > 0.3 {
            result.match_reason = Some("frecent".to_string());
        } else if session_boost > 0.2 {
            result.match_reason = Some("contextual".to_string());
        } else if trending > 0.5 {
            result.match_reason = Some("trending".to_string());
        } else if temporal > 0.1 {
            result.match_reason = Some("timely".to_string());
        }
    }

    results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_role_boost() {
        assert_eq!(UserRole::Enforcement.entity_boost(EntityType::Vehicle), 1.0);
        assert_eq!(UserRole::Leasing.entity_boost(EntityType::Person), 1.0);
        assert_eq!(UserRole::Maintenance.entity_boost(EntityType::Unit), 1.0);
    }

    #[test]
    fn test_frecency_recent_high_score() {
        let times = vec![60, 120, 180]; // 3 accesses in last 3 minutes
        let score = calculate_frecency(&times);
        assert!(score > 0.25, "Multiple recent accesses should score high: {}", score);
    }

    #[test]
    fn test_frecency_old_low_score() {
        let times = vec![604800 * 2]; // 1 access 2 weeks ago
        let score = calculate_frecency(&times);
        assert!(score < 0.05, "Old single access should score low: {}", score);
    }

    #[test]
    fn test_frecency_frequent_beats_single_recent() {
        let frequent = vec![3600, 7200, 10800, 14400]; // 4 accesses in last 4 hours
        let single = vec![60]; // 1 access 1 minute ago
        let freq_score = calculate_frecency(&frequent);
        let single_score = calculate_frecency(&single);
        assert!(
            freq_score > single_score,
            "Frequent recent accesses ({}) should beat single recent access ({})",
            freq_score,
            single_score
        );
    }

    #[test]
    fn test_frecency_score_via_signals() {
        let mut access_history = HashMap::new();
        access_history.insert("unit:test-1".to_string(), vec![60, 120, 180]);
        access_history.insert("unit:test-2".to_string(), vec![86400 * 7]); // 1 week ago

        let signals = UserSignals { access_history };

        let recent_score = signals.frecency_score("test-1", "unit");
        let old_score = signals.frecency_score("test-2", "unit");

        assert!(recent_score > old_score, "Recent accesses should score higher");
        assert!(recent_score > 0.2, "Recent accesses should have meaningful score");
    }
}
