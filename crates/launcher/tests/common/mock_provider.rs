//! Mock search provider for testing.

use async_trait::async_trait;
use launcher::{LauncherError, SearchProvider, SearchResult};
use sqlx::PgPool;
use std::collections::HashMap;

#[derive(Debug)]
pub struct MockSearchProvider {
    module_id: &'static str,
    entity_types: Vec<String>,
    items: Vec<MockItem>,
}

#[derive(Debug, Clone)]
pub struct MockItem {
    pub id: String,
    pub entity_type: String,
    pub title: String,
    pub keywords: Vec<String>,
}

impl MockSearchProvider {
    pub fn new(module_id: &'static str, entity_types: Vec<&str>) -> Self {
        Self {
            module_id,
            entity_types: entity_types.into_iter().map(String::from).collect(),
            items: Vec::new(),
        }
    }

    pub fn with_items(mut self, items: Vec<MockItem>) -> Self {
        self.items = items;
        self
    }
}

#[async_trait]
impl SearchProvider for MockSearchProvider {
    fn module_id(&self) -> &'static str {
        self.module_id
    }

    fn entity_types(&self) -> Vec<String> {
        self.entity_types.clone()
    }

    async fn search(
        &self,
        _pool: &PgPool,
        _scope_id: &str,
        query: &str,
        limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        let query_lower = query.to_lowercase();

        let results: Vec<SearchResult> = self
            .items
            .iter()
            .filter(|item| {
                item.title.to_lowercase().contains(&query_lower)
                    || item
                        .keywords
                        .iter()
                        .any(|k| k.to_lowercase().contains(&query_lower))
            })
            .take(limit as usize)
            .map(|item| SearchResult {
                id: item.id.clone(),
                entity_type: item.entity_type.clone(),
                title: item.title.clone(),
                subtitle: None,
                icon: "file".to_string(),
                href: format!("/{}/{}", item.entity_type, item.id),
                score: 0.5,
                match_reason: Some("contains".to_string()),
                deep_paths: vec![],
                context_hint: None,
                metadata: HashMap::new(),
            })
            .collect();

        Ok(results)
    }

    async fn get_by_id(
        &self,
        _pool: &PgPool,
        _scope_id: &str,
        entity_type: &str,
        id: &str,
    ) -> Result<Option<SearchResult>, LauncherError> {
        let item = self
            .items
            .iter()
            .find(|item| item.id == id && item.entity_type == entity_type);

        Ok(item.map(|item| SearchResult {
            id: item.id.clone(),
            entity_type: item.entity_type.clone(),
            title: item.title.clone(),
            subtitle: None,
            icon: "file".to_string(),
            href: format!("/{}/{}", item.entity_type, item.id),
            score: 1.0,
            match_reason: Some("exact".to_string()),
            deep_paths: vec![],
            context_hint: None,
            metadata: HashMap::new(),
        }))
    }
}
