//! Signal collection for personalized ranking.
//!
//! Loads user behavior signals from the database to power frecency-based ranking.

use sqlx::PgPool;
use std::collections::HashMap;
use uuid::Uuid;

use crate::search::{PropertySignals, UserSignals};

/// Load user signals for frecency calculation.
/// Returns individual access timestamps (not aggregated) for the past 30 days.
pub async fn load_user_signals(
    pool: &PgPool,
    user_id: Uuid,
    property_id: &str,
) -> Result<UserSignals, sqlx::Error> {
    let rows = sqlx::query_as::<_, (String, String, i64)>(
        r#"
        SELECT
            entity_id,
            entity_type,
            EXTRACT(EPOCH FROM (NOW() - created_at))::bigint as seconds_ago
        FROM launcher_access_log
        WHERE user_id = $1
          AND property_id = $2
          AND created_at > NOW() - INTERVAL '30 days'
        ORDER BY entity_id, entity_type, created_at DESC
        "#,
    )
    .bind(user_id)
    .bind(property_id)
    .fetch_all(pool)
    .await?;

    let mut access_history: HashMap<String, Vec<i64>> = HashMap::new();
    for (entity_id, entity_type, seconds_ago) in rows {
        let key = format!("{}:{}", entity_type, entity_id);
        access_history.entry(key).or_default().push(seconds_ago);
    }

    Ok(UserSignals {
        access_history,
        frecency: HashMap::new(),
    })
}

/// Load property-wide trending signals.
pub async fn load_property_signals(
    pool: &PgPool,
    property_id: &str,
) -> Result<PropertySignals, sqlx::Error> {
    let rows = sqlx::query_as::<_, (String, String, i64)>(
        r#"
        SELECT
            entity_id,
            entity_type,
            COUNT(DISTINCT user_id) as unique_users
        FROM launcher_access_log
        WHERE property_id = $1
          AND created_at > NOW() - INTERVAL '7 days'
        GROUP BY entity_id, entity_type
        HAVING COUNT(DISTINCT user_id) > 1
        ORDER BY unique_users DESC
        LIMIT 50
        "#,
    )
    .bind(property_id)
    .fetch_all(pool)
    .await?;

    // Normalize trending scores to 0-1 range
    let max_users = rows
        .first()
        .map(|(_, _, count)| *count as f64)
        .unwrap_or(1.0);
    let trending: HashMap<String, f64> = rows
        .into_iter()
        .map(|(entity_id, entity_type, unique_users)| {
            let key = format!("{}:{}", entity_type, entity_id);
            let score = (unique_users as f64) / max_users;
            (key, score)
        })
        .collect();

    Ok(PropertySignals { trending })
}

/// Record a search query for learning.
pub async fn record_search(
    pool: &PgPool,
    user_id: Uuid,
    property_id: &str,
    query: &str,
    result_count: i32,
) -> Result<Uuid, sqlx::Error> {
    let id = sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO launcher_searches (user_id, property_id, query, result_count)
        VALUES ($1, $2, $3, $4)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(property_id)
    .bind(query)
    .bind(result_count)
    .fetch_one(pool)
    .await?;

    Ok(id)
}

/// Record selection from search results.
pub async fn record_selection(
    pool: &PgPool,
    user_id: Uuid,
    property_id: &str,
    query: &str,
    selected_id: &str,
    selected_type: &str,
) -> Result<(), sqlx::Error> {
    // Update the most recent search with this query
    sqlx::query(
        r#"
        UPDATE launcher_searches
        SET selected_id = $4, selected_type = $5
        WHERE id = (
            SELECT id FROM launcher_searches
            WHERE user_id = $1 AND property_id = $2 AND query = $3
            ORDER BY created_at DESC
            LIMIT 1
        )
        "#,
    )
    .bind(user_id)
    .bind(property_id)
    .bind(query)
    .bind(selected_id)
    .bind(selected_type)
    .execute(pool)
    .await?;

    Ok(())
}

/// Record entity access (page view, edit, etc).
pub async fn record_access(
    pool: &PgPool,
    user_id: Uuid,
    property_id: &str,
    entity_type: &str,
    entity_id: &str,
    access_type: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO launcher_access_log (user_id, property_id, entity_type, entity_id, access_type)
        VALUES ($1, $2, $3, $4, $5)
        "#,
    )
    .bind(user_id)
    .bind(property_id)
    .bind(entity_type)
    .bind(entity_id)
    .bind(access_type)
    .execute(pool)
    .await?;

    Ok(())
}

/// Get recent items for suggestions.
/// Only considers accesses from the last 30 days.
pub async fn get_recent_items(
    pool: &PgPool,
    user_id: Uuid,
    property_id: &str,
    limit: i32,
) -> Result<Vec<(String, String)>, sqlx::Error> {
    let items = sqlx::query_as::<_, (String, String)>(
        r#"
        SELECT DISTINCT ON (entity_id, entity_type)
            entity_id,
            entity_type
        FROM launcher_access_log
        WHERE user_id = $1
          AND property_id = $2
          AND created_at > NOW() - INTERVAL '30 days'
        ORDER BY entity_id, entity_type, created_at DESC
        LIMIT $3
        "#,
    )
    .bind(user_id)
    .bind(property_id)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(items)
}

/// Cleanup old launcher data.
/// Deletes searches and access logs older than the specified days.
/// Returns (searches_deleted, accesses_deleted).
pub async fn cleanup_old_data(
    pool: &PgPool,
    retention_days: i32,
) -> Result<(u64, u64), sqlx::Error> {
    // Delete old searches
    let searches_result = sqlx::query(
        r#"
        DELETE FROM launcher_searches
        WHERE created_at < NOW() - INTERVAL '1 day' * $1
        "#,
    )
    .bind(retention_days)
    .execute(pool)
    .await?;

    // Delete old access logs
    let accesses_result = sqlx::query(
        r#"
        DELETE FROM launcher_access_log
        WHERE created_at < NOW() - INTERVAL '1 day' * $1
        "#,
    )
    .bind(retention_days)
    .execute(pool)
    .await?;

    Ok((
        searches_result.rows_affected(),
        accesses_result.rows_affected(),
    ))
}
