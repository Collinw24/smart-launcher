//! Settings registry for collecting and searching settings from multiple providers.

use super::provider::SettingsProvider;
use crate::search::SearchResult;
use std::collections::HashMap;
use std::sync::Arc;

/// Registry for collecting settings from multiple providers.
///
/// The registry aggregates settings from all registered providers and
/// provides unified search across all of them.
///
/// # Example
///
/// ```ignore
/// use launcher::settings::{SettingsRegistry, SettingsProvider};
/// use std::sync::Arc;
///
/// let mut registry = SettingsRegistry::new();
/// registry.register(Arc::new(MyModuleSettings));
/// registry.register(Arc::new(AnotherModuleSettings));
///
/// let results = registry.search("timezone", 10);
/// ```
#[derive(Debug, Default)]
pub struct SettingsRegistry {
    providers: Vec<Arc<dyn SettingsProvider>>,
}

impl SettingsRegistry {
    pub fn new() -> Self {
        Self {
            providers: Vec::new(),
        }
    }

    pub fn register(&mut self, provider: Arc<dyn SettingsProvider>) {
        self.providers.push(provider);
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchResult> {
        let query_lower = query.to_lowercase();

        self.providers
            .iter()
            .flat_map(|provider| provider.settings())
            .filter(|setting| {
                setting.label.to_lowercase().contains(&query_lower)
                    || setting.description.to_lowercase().contains(&query_lower)
                    || setting.section_title.to_lowercase().contains(&query_lower)
                    || setting.module_name.to_lowercase().contains(&query_lower)
                    || setting
                        .keywords
                        .iter()
                        .any(|kw| kw.to_lowercase().contains(&query_lower))
            })
            .take(limit)
            .map(|setting| SearchResult {
                id: format!("setting:{}", setting.key),
                entity_type: "setting".to_string(),
                title: setting.label.to_string(),
                subtitle: Some(format!(
                    "{} > {}",
                    setting.module_name, setting.section_title
                )),
                icon: "settings".to_string(),
                href: setting.href.to_string(),
                score: 0.8,
                match_reason: Some("contains".to_string()),
                deep_paths: vec![],
                context_hint: None,
                metadata: HashMap::new(),
            })
            .collect()
    }

    pub fn all_settings(&self) -> Vec<&super::SearchableSetting> {
        self.providers
            .iter()
            .flat_map(|provider| provider.settings())
            .collect()
    }
}
