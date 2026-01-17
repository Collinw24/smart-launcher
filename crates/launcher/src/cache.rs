//! Redis cache for adaptive ranking signals.
//!
//! A simplified cache implementation for the launcher module's adaptive ranking.
//! Gracefully degrades to no-op when Redis is unavailable.

use redis::aio::ConnectionManager;
use redis::AsyncCommands;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Cache service with optional Redis connection.
#[derive(Clone)]
pub struct Cache {
    conn: Option<Arc<RwLock<ConnectionManager>>>,
}

impl Cache {
    /// Create a new cache from Redis URL (typically from REDIS_URL env var).
    pub async fn new(redis_url: Option<&str>) -> Self {
        let conn = match redis_url {
            Some(url) => match redis::Client::open(url) {
                Ok(client) => match ConnectionManager::new(client).await {
                    Ok(cm) => {
                        tracing::debug!("Launcher cache connected to Redis");
                        Some(Arc::new(RwLock::new(cm)))
                    }
                    Err(e) => {
                        tracing::warn!("Launcher cache: Redis connection failed: {}", e);
                        None
                    }
                },
                Err(e) => {
                    tracing::warn!("Launcher cache: Redis client creation failed: {}", e);
                    None
                }
            },
            None => {
                tracing::debug!("Launcher cache: No Redis URL, caching disabled");
                None
            }
        };
        Self { conn }
    }

    /// Create a cache key from segments.
    pub fn key(segments: &[&str]) -> String {
        segments.join(":")
    }

    /// Check if cache is connected.
    pub fn is_connected(&self) -> bool {
        self.conn.is_some()
    }

    /// Get all fields from a Redis hash.
    pub async fn hgetall(&self, key: &str) -> Option<HashMap<String, String>> {
        let conn = self.conn.as_ref()?;
        let mut conn = conn.write().await;

        match conn.hgetall::<_, HashMap<String, String>>(key).await {
            Ok(map) if !map.is_empty() => Some(map),
            Ok(_) => None,
            Err(e) => {
                tracing::warn!("Cache hgetall failed for {}: {}", key, e);
                None
            }
        }
    }

    /// Set a hash field value.
    pub async fn hset(&self, key: &str, field: &str, value: &str) {
        let Some(conn) = self.conn.as_ref() else {
            return;
        };
        let mut conn = conn.write().await;

        if let Err(e) = conn.hset::<_, _, _, ()>(key, field, value).await {
            tracing::warn!("Cache hset failed for {}:{}: {}", key, field, e);
        }
    }

    /// Increment a hash field by a float with capping.
    pub async fn hincrby_capped(
        &self,
        key: &str,
        field: &str,
        delta: f64,
        cap: f64,
    ) -> Option<f64> {
        let conn = self.conn.as_ref()?;
        let mut conn = conn.write().await;

        let current: f64 = conn
            .hget::<_, _, Option<String>>(key, field)
            .await
            .ok()
            .flatten()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0.0);

        let new_value = (current + delta).clamp(-cap.abs(), cap.abs());

        if let Err(e) = conn
            .hset::<_, _, _, ()>(key, field, new_value.to_string())
            .await
        {
            tracing::warn!("Cache hincrby_capped failed for {}:{}: {}", key, field, e);
            return None;
        }

        Some(new_value)
    }

    /// Increment a hash field by an integer.
    pub async fn hincrby(&self, key: &str, field: &str, delta: i64) -> Option<i64> {
        let conn = self.conn.as_ref()?;
        let mut conn = conn.write().await;

        match conn.hincr::<_, _, _, i64>(key, field, delta).await {
            Ok(v) => Some(v),
            Err(e) => {
                tracing::warn!("Cache hincrby failed for {}:{}: {}", key, field, e);
                None
            }
        }
    }

    /// Increment sorted set member score.
    pub async fn zincrby(&self, key: &str, member: &str, delta: f64) -> Option<f64> {
        let conn = self.conn.as_ref()?;
        let mut conn = conn.write().await;

        match conn.zincr::<_, _, _, f64>(key, member, delta).await {
            Ok(v) => Some(v),
            Err(e) => {
                tracing::warn!("Cache zincrby failed for {}:{}: {}", key, member, e);
                None
            }
        }
    }

    /// Get top N members from sorted set with scores.
    pub async fn zrevrange_with_scores(&self, key: &str, count: usize) -> Vec<(String, f64)> {
        let Some(conn) = self.conn.as_ref() else {
            return vec![];
        };
        let mut conn = conn.write().await;

        match conn
            .zrevrange_withscores::<_, Vec<(String, f64)>>(key, 0, count as isize - 1)
            .await
        {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!("Cache zrevrange failed for {}: {}", key, e);
                vec![]
            }
        }
    }

    /// Remove sorted set members with scores in range.
    pub async fn zremrangebyscore(&self, key: &str, min: f64, max: f64) -> Option<u64> {
        let conn = self.conn.as_ref()?;
        let mut conn = conn.write().await;

        match conn.zrembyscore::<_, _, _, u64>(key, min, max).await {
            Ok(v) => Some(v),
            Err(e) => {
                tracing::warn!("Cache zremrangebyscore failed for {}: {}", key, e);
                None
            }
        }
    }

    /// Multiply all scores in a sorted set by a factor (for decay).
    pub async fn zset_multiply_scores(&self, key: &str, factor: f64) {
        let Some(conn) = self.conn.as_ref() else {
            return;
        };
        let mut conn = conn.write().await;

        let members: Vec<(String, f64)> = match conn.zrange_withscores(key, 0, -1).await {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!("Cache zset_multiply read failed for {}: {}", key, e);
                return;
            }
        };

        if members.is_empty() {
            return;
        }

        let mut pipe = redis::pipe();
        for (member, score) in &members {
            pipe.zadd(key, member, score * factor);
        }

        if let Err(e) = pipe.query_async::<()>(&mut *conn).await {
            tracing::warn!("Cache zset_multiply write failed for {}: {}", key, e);
        }
    }

    /// Set key expiration.
    pub async fn expire(&self, key: &str, seconds: u64) {
        let Some(conn) = self.conn.as_ref() else {
            return;
        };
        let mut conn = conn.write().await;

        if let Err(e) = conn.expire::<_, ()>(key, seconds as i64).await {
            tracing::warn!("Cache expire failed for {}: {}", key, e);
        }
    }

    /// Delete a key.
    pub async fn delete(&self, key: &str) {
        let Some(conn) = self.conn.as_ref() else {
            return;
        };
        let mut conn = conn.write().await;

        if let Err(e) = conn.del::<_, ()>(key).await {
            tracing::warn!("Cache delete failed for {}: {}", key, e);
        }
    }

    /// Get a string value.
    pub async fn get(&self, key: &str) -> Option<String> {
        let conn = self.conn.as_ref()?;
        let mut conn = conn.write().await;

        match conn.get::<_, Option<String>>(key).await {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!("Cache get failed for {}: {}", key, e);
                None
            }
        }
    }

    /// Set a string value with expiration.
    pub async fn setex(&self, key: &str, value: &str, seconds: u64) {
        let Some(conn) = self.conn.as_ref() else {
            return;
        };
        let mut conn = conn.write().await;

        if let Err(e) = conn.set_ex::<_, _, ()>(key, value, seconds).await {
            tracing::warn!("Cache setex failed for {}: {}", key, e);
        }
    }
}
