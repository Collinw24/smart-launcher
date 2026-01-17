//! Signal loading from Redis.

use super::sequences::predict_next_type;
use super::signals::{AdaptiveContext, AdaptiveUserSignals, PropertyTrending, RoleWeights};
use crate::cache::Cache;
use std::collections::HashMap;

const TRENDING_LIMIT: usize = 20;

pub async fn load_adaptive_context(
    cache: &Cache,
    user_id: &str,
    role: &str,
    property_id: &str,
    current_type: Option<&str>,
) -> AdaptiveContext {
    if !cache.is_connected() {
        return AdaptiveContext::default();
    }

    let (user_signals, role_weights, property_trending, predicted_next) = tokio::join!(
        load_user_signals(cache, user_id),
        load_role_weights(cache, role),
        load_property_trending(cache, property_id),
        async {
            match current_type {
                Some(t) => predict_next_type(cache, user_id, t).await,
                None => None,
            }
        }
    );

    AdaptiveContext {
        user_signals,
        role_weights,
        property_trending,
        predicted_next_type: predicted_next,
    }
}

async fn load_user_signals(cache: &Cache, user_id: &str) -> AdaptiveUserSignals {
    let bias_key = Cache::key(&["launcher", "user", user_id, "type_bias"]);
    let seq_key = Cache::key(&["launcher", "user", user_id, "sequences"]);

    let (biases, sequences) = tokio::join!(cache.hgetall(&bias_key), cache.hgetall(&seq_key));

    let type_biases = biases
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(k, v)| Some((k, v.parse().ok()?)))
        .collect();

    let sequence_counts = sequences
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(k, v)| Some((k, v.parse().ok()?)))
        .collect();

    AdaptiveUserSignals {
        type_biases,
        sequence_counts,
    }
}

async fn load_role_weights(cache: &Cache, role: &str) -> RoleWeights {
    let weights_key = Cache::key(&["launcher", "role", role, "weights"]);
    let weights = cache.hgetall(&weights_key).await.unwrap_or_default();

    let entity_weights: HashMap<String, f64> = weights
        .into_iter()
        .filter_map(|(k, v)| Some((k, v.parse().ok()?)))
        .collect();

    RoleWeights { entity_weights }
}

async fn load_property_trending(cache: &Cache, property_id: &str) -> PropertyTrending {
    let trending_key = Cache::key(&["launcher", "property", property_id, "trending"]);
    let items = cache
        .zrevrange_with_scores(&trending_key, TRENDING_LIMIT)
        .await;
    PropertyTrending { items }
}
