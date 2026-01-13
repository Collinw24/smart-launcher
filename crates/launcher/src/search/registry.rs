//! Search registry for collecting and calling providers.
//!
//! The registry collects all registered SearchProviders and calls them
//! in parallel with timeout protection. A partial "fast" result is always
//! better than a complete "slow" result in a launcher.

use itertools::{Either, Itertools};
use sqlx::PgPool;
use std::sync::Arc;
use std::time::Duration;

use super::models::SearchResult;
use super::provider::SearchProvider;

/// Default timeout for each provider (500ms).
/// Allows time for SQL queries with JOINs and fuzzy matching while
/// still maintaining responsive UX. The frontend already debounces 150ms.
const PROVIDER_TIMEOUT_MS: u64 = 500;

#[derive(Debug, Default)]
pub struct SearchRegistry {
    providers: Vec<Arc<dyn SearchProvider>>,
    timeout: Duration,
}

impl SearchRegistry {
    pub fn new() -> Self {
        Self {
            providers: Vec::new(),
            timeout: Duration::from_millis(PROVIDER_TIMEOUT_MS),
        }
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn register(&mut self, provider: Arc<dyn SearchProvider>) {
        tracing::debug!(
            "Registering search provider: {} (entities: {:?})",
            provider.module_id(),
            provider.entity_types()
        );
        self.providers.push(provider);
    }

    pub fn providers(&self) -> &[Arc<dyn SearchProvider>] {
        &self.providers
    }

    /// Search all providers in parallel with timeout protection.
    ///
    /// Each provider gets `timeout` duration to respond. Providers that
    /// timeout or error are logged but don't block the response.
    /// Partial results are returned immediately.
    pub async fn search_all(
        &self,
        pool: &PgPool,
        property_id: &str,
        query: &str,
        limit_per_provider: i32,
    ) -> Vec<SearchResult> {
        let timeout = self.timeout;

        let futures: Vec<_> = self
            .providers
            .iter()
            .map(|p| {
                let pool = pool.clone();
                let property_id = property_id.to_string();
                let query = query.to_string();
                let provider = Arc::clone(p);
                let module_id = provider.module_id().to_string();

                async move {
                    let result = tokio::time::timeout(
                        timeout,
                        provider.search(&pool, &property_id, &query, limit_per_provider),
                    )
                    .await;

                    (module_id, result)
                }
            })
            .collect();

        let outcomes = futures::future::join_all(futures).await;

        let (successes, failures): (Vec<_>, Vec<_>) =
            outcomes.into_iter().partition_map(|(module_id, result)| {
                match result {
                    Ok(Ok(items)) => Either::Left(items),
                    Ok(Err(e)) => {
                        tracing::warn!(
                            module = %module_id,
                            error = ?e,
                            "Search provider error"
                        );
                        Either::Right(module_id)
                    }
                    Err(_elapsed) => {
                        tracing::warn!(
                            module = %module_id,
                            timeout_ms = timeout.as_millis(),
                            "Search provider timed out"
                        );
                        Either::Right(module_id)
                    }
                }
            });

        if !failures.is_empty() {
            tracing::debug!(
                failed_providers = ?failures,
                successful_count = successes.len(),
                "Partial search results due to provider failures/timeouts"
            );
        }

        successes.into_iter().flatten().collect()
    }

    /// Search with extended timeout for less latency-sensitive operations.
    pub async fn search_all_extended(
        &self,
        pool: &PgPool,
        property_id: &str,
        query: &str,
        limit_per_provider: i32,
        timeout: Duration,
    ) -> Vec<SearchResult> {
        let futures: Vec<_> = self
            .providers
            .iter()
            .map(|p| {
                let pool = pool.clone();
                let property_id = property_id.to_string();
                let query = query.to_string();
                let provider = Arc::clone(p);

                async move {
                    tokio::time::timeout(
                        timeout,
                        provider.search(&pool, &property_id, &query, limit_per_provider),
                    )
                    .await
                }
            })
            .collect();

        let results = futures::future::join_all(futures).await;

        results
            .into_iter()
            .filter_map(|r| match r {
                Ok(Ok(items)) => Some(items),
                _ => None,
            })
            .flatten()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_creation() {
        let registry = SearchRegistry::new();
        assert!(registry.providers().is_empty());
    }

    #[test]
    fn test_custom_timeout() {
        let registry = SearchRegistry::new().with_timeout(Duration::from_millis(100));
        assert_eq!(registry.timeout, Duration::from_millis(100));
    }
}
