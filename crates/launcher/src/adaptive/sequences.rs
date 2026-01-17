//! Sequence prediction for adaptive ranking.

use crate::cache::Cache;

const MIN_OCCURRENCES: i64 = 3;
const MIN_PROBABILITY: f64 = 0.30;

pub async fn predict_next_type(cache: &Cache, user_id: &str, current_type: &str) -> Option<String> {
    let seq_key = Cache::key(&["launcher", "user", user_id, "sequences"]);
    let sequences = cache.hgetall(&seq_key).await?;

    let prefix = format!("{}:", current_type);
    let transitions: Vec<_> = sequences
        .iter()
        .filter(|(key, _)| key.starts_with(&prefix))
        .filter_map(|(key, value)| {
            let to_type = key.strip_prefix(&prefix)?;
            let count: i64 = value.parse().ok()?;
            Some((to_type.to_string(), count))
        })
        .collect();

    if transitions.is_empty() {
        return None;
    }

    let total: i64 = transitions.iter().map(|(_, c)| c).sum();
    if total < MIN_OCCURRENCES {
        return None;
    }

    let (best_type, best_count) = transitions.into_iter().max_by_key(|(_, count)| *count)?;
    let probability = best_count as f64 / total as f64;

    if best_count >= MIN_OCCURRENCES && probability >= MIN_PROBABILITY {
        Some(best_type)
    } else {
        None
    }
}
