//! Smart ranking algorithm for search results.
//!
//! Combines multiple signals to rank results by relevance:
//! - Recency: Items the user accessed recently
//! - Frequency: Items the user accesses often
//! - Trending: Items popular across the property
//! - Role relevance: Items matching user's role
//! - Text match quality: How well the query matches
//! - Session context: What the user is currently working on
//! - Temporal patterns: Time-of-day, day-of-week relevance

use super::models::{EntityType, MatchType, SearchResult};
use crate::context::{SessionContext, TemporalContext, get_temporal_entity_boost};

/// Ranking weights for different signals.
#[derive(Debug, Clone, Copy)]
pub struct RankingWeights {
    pub recency: f64,
    pub frequency: f64,
    pub trending: f64,
    pub role_relevance: f64,
    pub text_match: f64,
    pub session_context: f64,
    pub temporal: f64,
}

impl Default for RankingWeights {
    fn default() -> Self {
        Self {
            recency: 0.25,
            frequency: 0.15,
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

/// User signals for personalized ranking.
#[derive(Debug, Clone, Default)]
pub struct UserSignals {
    /// Recent entity accesses: (entity_id, entity_type, seconds_ago)
    pub recent_accesses: Vec<(String, String, i64)>,
    /// Frequency counts: (entity_id, entity_type, count)
    pub frequency_counts: Vec<(String, String, i64)>,
}

impl UserSignals {
    /// Calculate recency score for an entity (0.0 - 1.0).
    /// More recent = higher score, with exponential decay.
    pub fn recency_score(&self, entity_id: &str, entity_type: &str) -> f64 {
        self.recent_accesses
            .iter()
            .find(|(id, et, _)| id == entity_id && et == entity_type)
            .map(|(_, _, seconds_ago)| {
                // Exponential decay: half-life of 24 hours
                let hours = *seconds_ago as f64 / 3600.0;
                (-hours / 24.0_f64.ln()).exp()
            })
            .unwrap_or(0.0)
    }

    /// Calculate frequency score for an entity (0.0 - 1.0).
    /// Capped at 10 accesses = 1.0.
    pub fn frequency_score(&self, entity_id: &str, entity_type: &str) -> f64 {
        self.frequency_counts
            .iter()
            .find(|(id, et, _)| id == entity_id && et == entity_type)
            .map(|(_, _, count)| (*count as f64 / 10.0).min(1.0))
            .unwrap_or(0.0)
    }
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

        // Calculate individual scores
        let recency = user_signals.recency_score(&result.id, entity_type_str);
        let frequency = user_signals.frequency_score(&result.id, entity_type_str);
        let trending = property_signals.trending_score(&result.id, entity_type_str);
        let role_boost = user_role.entity_boost(result.entity_type);

        // Text match score from the match reason
        let text_match = match result.match_reason.as_deref() {
            Some("exact") => MatchType::Exact.base_score(),
            Some("prefix") => MatchType::Prefix.base_score(),
            Some("contains") => MatchType::Contains.base_score(),
            Some("fuzzy") => MatchType::Fuzzy.base_score(),
            _ => 0.5,
        };

        // Temporal boost based on time of day/week/month
        let temporal = get_temporal_entity_boost(result.entity_type, &temporal_ctx, Some(role_str));

        // Combine with weights (session context handled separately when available)
        result.score = weights.recency * recency
            + weights.frequency * frequency
            + weights.trending * trending
            + weights.role_relevance * role_boost
            + weights.text_match * text_match
            + weights.temporal * temporal;

        // Update match reason to reflect ranking
        if recency > 0.5 {
            result.match_reason = Some("recent".to_string());
        } else if frequency > 0.5 {
            result.match_reason = Some("frequent".to_string());
        } else if trending > 0.5 {
            result.match_reason = Some("trending".to_string());
        } else if temporal > 0.1 {
            result.match_reason = Some("timely".to_string());
        }
    }

    // Sort by score descending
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

        // Calculate individual scores
        let recency = user_signals.recency_score(&result.id, entity_type_str);
        let frequency = user_signals.frequency_score(&result.id, entity_type_str);
        let trending = property_signals.trending_score(&result.id, entity_type_str);
        let role_boost = user_role.entity_boost(result.entity_type);

        // Text match score from the match reason
        let text_match = match result.match_reason.as_deref() {
            Some("exact") => MatchType::Exact.base_score(),
            Some("prefix") => MatchType::Prefix.base_score(),
            Some("contains") => MatchType::Contains.base_score(),
            Some("fuzzy") => MatchType::Fuzzy.base_score(),
            _ => 0.5,
        };

        // Temporal boost
        let temporal = get_temporal_entity_boost(result.entity_type, &temporal_ctx, Some(role_str));

        // Session context boost
        let session_boost = session
            .map(|s| crate::context::boost_score_by_context(result.entity_type, &result.id, s))
            .unwrap_or(0.0);

        // Combine all signals
        result.score = weights.recency * recency
            + weights.frequency * frequency
            + weights.trending * trending
            + weights.role_relevance * role_boost
            + weights.text_match * text_match
            + weights.temporal * temporal
            + weights.session_context * session_boost;

        // Update context hint based on what boosted this result
        if session_boost > 0.1 {
            result.context_hint = Some("Related to current task".to_string());
        } else if temporal > 0.1 {
            result.context_hint = Some("Common at this time".to_string());
        }

        // Update match reason to reflect ranking
        if recency > 0.5 {
            result.match_reason = Some("recent".to_string());
        } else if frequency > 0.5 {
            result.match_reason = Some("frequent".to_string());
        } else if session_boost > 0.2 {
            result.match_reason = Some("contextual".to_string());
        } else if trending > 0.5 {
            result.match_reason = Some("trending".to_string());
        } else if temporal > 0.1 {
            result.match_reason = Some("timely".to_string());
        }
    }

    // Sort by score descending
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
    fn test_recency_decay() {
        let id = "test-unit-1".to_string();
        let signals = UserSignals {
            recent_accesses: vec![
                (id.clone(), "unit".to_string(), 0),      // Just now
                ("test-unit-2".to_string(), "unit".to_string(), 86400), // 24h ago
            ],
            frequency_counts: vec![],
        };

        let recent_score = signals.recency_score(&id, "unit");
        assert!(recent_score > 0.9, "Recent item should score high");
    }
}
