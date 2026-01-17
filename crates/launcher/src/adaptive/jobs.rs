//! Background jobs for adaptive ranking maintenance.

use crate::cache::Cache;
use crm_core::{JobError, JobResult};
use sqlx::PgPool;
use std::collections::HashMap;

const ROLE_WEIGHTS_TTL: u64 = 24 * 60 * 60;

pub async fn aggregate_role_stats(pool: &PgPool, cache: &Cache) -> Result<JobResult, JobError> {
    let start = std::time::Instant::now();

    let role_stats = sqlx::query_as::<_, (String, String, i64)>(
        r#"
        SELECT u.role, l.entity_type, COUNT(*) as access_count
        FROM launcher_access_log l
        JOIN users u ON l.user_id::uuid = u.id
        WHERE l.created_at > NOW() - INTERVAL '30 days'
        GROUP BY u.role, l.entity_type
        ORDER BY u.role, access_count DESC
        "#,
    )
    .fetch_all(pool)
    .await
    .map_err(JobError::Database)?;

    if role_stats.is_empty() {
        return Ok(JobResult {
            success: true,
            items_processed: 0,
            message: Some("No access data found for role aggregation".to_string()),
            duration_ms: start.elapsed().as_millis() as u64,
        });
    }

    let mut by_role: HashMap<String, HashMap<String, i64>> = HashMap::new();
    for (role, entity_type, count) in role_stats {
        by_role.entry(role).or_default().insert(entity_type, count);
    }

    let mut roles_processed = 0;
    for (role, type_counts) in by_role {
        let total: i64 = type_counts.values().sum();
        if total == 0 {
            continue;
        }

        let weights_key = Cache::key(&["launcher", "role", &role, "weights"]);
        for (entity_type, count) in &type_counts {
            let weight = *count as f64 / total as f64;
            cache
                .hset(&weights_key, entity_type, &weight.to_string())
                .await;
        }
        cache.expire(&weights_key, ROLE_WEIGHTS_TTL).await;
        roles_processed += 1;
    }

    Ok(JobResult {
        success: true,
        items_processed: roles_processed,
        message: Some(format!("Aggregated weights for {} roles", roles_processed)),
        duration_ms: start.elapsed().as_millis() as u64,
    })
}

pub async fn decay_trending(pool: &PgPool, cache: &Cache) -> Result<JobResult, JobError> {
    let start = std::time::Instant::now();
    let decay_factor = 0.95;
    let min_score = 0.1;

    let property_ids =
        sqlx::query_scalar::<_, String>("SELECT id FROM properties WHERE status = 'active'")
            .fetch_all(pool)
            .await
            .map_err(JobError::Database)?;

    let mut properties_processed = 0;
    for property_id in &property_ids {
        let trending_key = Cache::key(&["launcher", "property", property_id, "trending"]);
        cache
            .zset_multiply_scores(&trending_key, decay_factor)
            .await;
        cache.zremrangebyscore(&trending_key, 0.0, min_score).await;
        properties_processed += 1;
    }

    Ok(JobResult {
        success: true,
        items_processed: properties_processed,
        message: Some(format!(
            "Applied {}% decay to {} properties",
            ((1.0 - decay_factor) * 100.0) as u32,
            properties_processed
        )),
        duration_ms: start.elapsed().as_millis() as u64,
    })
}

pub async fn cleanup_old_signals(cache: &Cache) -> Result<JobResult, JobError> {
    let start = std::time::Instant::now();
    let _ = cache;
    Ok(JobResult {
        success: true,
        items_processed: 0,
        message: Some("Signal cleanup delegated to Redis TTL".to_string()),
        duration_ms: start.elapsed().as_millis() as u64,
    })
}
