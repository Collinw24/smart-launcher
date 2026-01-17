//! Session management for the launcher.
//!
//! Provides in-request session context tracking for contextual ranking.
//! Sessions are stored in Redis with automatic expiration.

use crate::cache::Cache;
use crate::context::SessionContext;
use uuid::Uuid;

const SESSION_TTL_SECONDS: u64 = 3600; // 1 hour
const MAX_SESSION_ENTRIES: usize = 50; // Limit stored history per session

/// Load session context for a user from Redis.
pub async fn load_session(cache: &Cache, user_id: Uuid, scope_id: &str) -> Option<SessionContext> {
    let key = session_key(user_id, scope_id);
    let json = cache.get(&key).await?;

    match serde_json::from_str::<SessionContext>(&json) {
        Ok(ctx) => Some(ctx),
        Err(e) => {
            tracing::warn!(user_id = %user_id, "Failed to parse session: {}", e);
            None
        }
    }
}

/// Save session context to Redis.
pub async fn save_session(cache: &Cache, session: &SessionContext) {
    let user_id = match Uuid::parse_str(&session.user_id) {
        Ok(id) => id,
        Err(_) => return,
    };

    let key = session_key(user_id, &session.scope_id);

    // Trim to prevent unbounded growth
    let mut trimmed = session.clone();
    if trimmed.entity_accesses.len() > MAX_SESSION_ENTRIES {
        let start = trimmed.entity_accesses.len() - MAX_SESSION_ENTRIES;
        trimmed.entity_accesses = trimmed.entity_accesses[start..].to_vec();
    }
    if trimmed.search_history.len() > MAX_SESSION_ENTRIES {
        let start = trimmed.search_history.len() - MAX_SESSION_ENTRIES;
        trimmed.search_history = trimmed.search_history[start..].to_vec();
    }
    if trimmed.action_history.len() > MAX_SESSION_ENTRIES {
        let start = trimmed.action_history.len() - MAX_SESSION_ENTRIES;
        trimmed.action_history = trimmed.action_history[start..].to_vec();
    }

    match serde_json::to_string(&trimmed) {
        Ok(json) => cache.setex(&key, &json, SESSION_TTL_SECONDS).await,
        Err(e) => tracing::warn!(user_id = %user_id, "Failed to serialize session: {}", e),
    }
}

/// Update session with an entity access.
pub async fn record_session_access(
    cache: &Cache,
    user_id: Uuid,
    scope_id: &str,
    entity_type: &str,
    entity_id: &str,
) {
    let mut session = load_session(cache, user_id, scope_id)
        .await
        .unwrap_or_else(|| SessionContext::new(user_id.to_string(), scope_id.to_string()));

    session.record_entity_access(entity_type, entity_id, None);
    save_session(cache, &session).await;
}

/// Update session with a search and optional selection.
pub async fn record_session_search(
    cache: &Cache,
    user_id: Uuid,
    scope_id: &str,
    query: &str,
    results_count: usize,
    selected: Option<(&str, &str)>,
) {
    let mut session = load_session(cache, user_id, scope_id)
        .await
        .unwrap_or_else(|| SessionContext::new(user_id.to_string(), scope_id.to_string()));

    session.record_search(query, results_count, selected);
    save_session(cache, &session).await;
}

fn session_key(user_id: Uuid, scope_id: &str) -> String {
    format!("launcher:session:{}:{}", scope_id, user_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_session_key_format() {
        let user_id = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let key = session_key(user_id, "prop_123");
        assert!(key.contains("prop_123"));
        assert!(key.contains("00000000-0000-0000-0000-000000000001"));
    }
}
