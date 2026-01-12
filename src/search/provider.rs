//! Search provider trait for modular entity search.
//!
//! Modules implement SearchProvider to participate in launcher search.
//! The SearchRegistry collects providers and calls them in parallel.

use async_trait::async_trait;
use sqlx::PgPool;
use std::fmt::Debug;

use super::models::{DeepPath, EntityType, SearchResult};
use crate::error::LauncherError;

#[async_trait]
pub trait SearchProvider: Send + Sync + Debug {
    fn module_id(&self) -> &'static str;

    fn entity_types(&self) -> &[EntityType];

    async fn search(
        &self,
        pool: &PgPool,
        property_id: &str,
        query: &str,
        limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError>;

    fn deep_paths(&self, entity_type: EntityType) -> Vec<DeepPath> {
        super::deep_paths::get_deep_paths(entity_type)
    }
}
