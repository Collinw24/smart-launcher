//! Common test utilities for launcher integration tests.

pub mod mock_provider;

pub use mock_provider::MockSearchProvider;
use std::sync::Arc;

use launcher::{SearchRegistry, SettingsProvider, SettingsRegistry};

pub fn create_test_search_registry() -> SearchRegistry {
    let mut registry = SearchRegistry::new();
    registry.register(Arc::new(MockSearchProvider::new("products", vec!["product"])));
    registry.register(Arc::new(MockSearchProvider::new("orders", vec!["order"])));
    registry
}

#[derive(Debug)]
pub struct TestSettingsProvider;

impl SettingsProvider for TestSettingsProvider {
    fn module_id(&self) -> &'static str {
        "test"
    }

    fn settings(&self) -> &[launcher::SearchableSetting] {
        &[launcher::SearchableSetting {
            key: "test.setting",
            label: "Test Setting",
            description: "A test setting",
            keywords: &["test"],
            module_id: "test",
            module_name: "Test",
            section_id: "test",
            section_title: "Test Section",
            href: "/settings#test.setting",
        }]
    }
}

pub fn create_test_settings_registry() -> SettingsRegistry {
    let mut registry = SettingsRegistry::new();
    registry.register(Arc::new(TestSettingsProvider));
    registry
}
