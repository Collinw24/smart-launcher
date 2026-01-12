//! Search registry for collecting and calling providers.
//!
//! The registry collects all registered SearchProviders and calls them
//! in parallel via futures::future::join_all.

use sqlx::PgPool;
use std::sync::Arc;

use super::models::SearchResult;
use super::provider::SearchProvider;

#[derive(Debug, Default)]
pub struct SearchRegistry {
    providers: Vec<Arc<dyn SearchProvider>>,
}

impl SearchRegistry {
    pub fn new() -> Self {
        Self {
            providers: Vec::new(),
        }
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

    pub async fn search_all(
        &self,
        pool: &PgPool,
        property_id: &str,
        query: &str,
        limit_per_provider: i32,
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
                    provider
                        .search(&pool, &property_id, &query, limit_per_provider)
                        .await
                }
            })
            .collect();

        let results = futures::future::join_all(futures).await;

        results
            .into_iter()
            .filter_map(|r| match r {
                Ok(items) => Some(items),
                Err(e) => {
                    tracing::warn!("Search provider error: {:?}", e);
                    None
                }
            })
            .flatten()
            .collect()
    }
}
