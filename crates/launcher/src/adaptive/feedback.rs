//! Feedback processor for implicit learning.

use crate::cache::Cache;

const SELECTION_BOOST: f64 = 0.05;
const ALTERNATIVE_PENALTY: f64 = 0.01;
const BIAS_CAP: f64 = 0.3;
const TRENDING_BOOST: f64 = 1.0;
const USER_SIGNALS_TTL: u64 = 30 * 24 * 60 * 60;

pub struct FeedbackProcessor {
    cache: Cache,
}

impl FeedbackProcessor {
    pub fn new(cache: Cache) -> Self {
        Self { cache }
    }

    pub async fn on_selection(&self, user_id: &str, selected_type: &str, shown_types: &[String]) {
        let bias_key = Cache::key(&["launcher", "user", user_id, "type_bias"]);
        self.cache
            .hincrby_capped(&bias_key, selected_type, SELECTION_BOOST, BIAS_CAP)
            .await;

        for alt_type in shown_types {
            if alt_type != selected_type {
                self.cache
                    .hincrby_capped(&bias_key, alt_type, -ALTERNATIVE_PENALTY, BIAS_CAP)
                    .await;
            }
        }
        self.cache.expire(&bias_key, USER_SIGNALS_TTL).await;
    }

    pub async fn update_sequence(&self, user_id: &str, from_type: &str, to_type: &str) {
        let seq_key = Cache::key(&["launcher", "user", user_id, "sequences"]);
        let field = format!("{}:{}", from_type, to_type);
        self.cache.hincrby(&seq_key, &field, 1).await;
        self.cache.expire(&seq_key, USER_SIGNALS_TTL).await;
    }

    pub async fn bump_trending(&self, property_id: &str, entity_key: &str) {
        let trending_key = Cache::key(&["launcher", "property", property_id, "trending"]);
        self.cache
            .zincrby(&trending_key, entity_key, TRENDING_BOOST)
            .await;
    }
}
