//! Settings search for the Smart Launcher.
//!
//! Provides searchable settings that can be discovered via the launcher.
//! Settings are defined by implementing the `SettingsProvider` trait.
//!
//! # Example
//!
//! ```ignore
//! use launcher::settings::{SettingsProvider, SettingsRegistry, SearchableSetting};
//! use std::sync::Arc;
//!
//! #[derive(Debug)]
//! pub struct MySettings;
//!
//! static MY_SETTINGS: &[SearchableSetting] = &[
//!     SearchableSetting {
//!         key: "my.setting",
//!         label: "My Setting",
//!         description: "Configure my feature",
//!         keywords: &["setting"],
//!         module_id: "my_module",
//!         module_name: "My Module",
//!         section_id: "general",
//!         section_title: "General",
//!         href: "/settings#my.setting",
//!     },
//! ];
//!
//! impl SettingsProvider for MySettings {
//!     fn module_id(&self) -> &'static str { "my_module" }
//!     fn settings(&self) -> &[SearchableSetting] { MY_SETTINGS }
//! }
//!
//! let mut registry = SettingsRegistry::new();
//! registry.register(Arc::new(MySettings));
//! let results = registry.search("setting", 10);
//! ```

mod provider;
mod registry;

pub use provider::SettingsProvider;
pub use registry::SettingsRegistry;

use serde::Serialize;

/// A searchable setting for the launcher.
#[derive(Debug, Clone, Serialize)]
pub struct SearchableSetting {
    /// Unique key (e.g., "parking.replacementFee")
    pub key: &'static str,
    /// Display label
    pub label: &'static str,
    /// Description text
    pub description: &'static str,
    /// Search keywords
    pub keywords: &'static [&'static str],
    /// Module ID
    pub module_id: &'static str,
    /// Module display name
    pub module_name: &'static str,
    /// Section ID
    pub section_id: &'static str,
    /// Section title
    pub section_title: &'static str,
    /// Link to settings page
    pub href: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[derive(Debug)]
    struct TestProvider;

    static TEST_SETTINGS: &[SearchableSetting] = &[SearchableSetting {
        key: "test.setting",
        label: "Test Setting",
        description: "A test setting for unit tests",
        keywords: &["test", "demo"],
        module_id: "test",
        module_name: "Test Module",
        section_id: "test-section",
        section_title: "Test Section",
        href: "/settings#test.setting",
    }];

    impl SettingsProvider for TestProvider {
        fn module_id(&self) -> &'static str {
            "test"
        }

        fn settings(&self) -> &[SearchableSetting] {
            TEST_SETTINGS
        }
    }

    #[test]
    fn test_registry_search() {
        let mut registry = SettingsRegistry::new();
        registry.register(Arc::new(TestProvider));

        let results = registry.search("test", 10);
        assert!(!results.is_empty());
        assert!(results[0].title.contains("Test"));
    }

    #[test]
    fn test_registry_search_by_keyword() {
        let mut registry = SettingsRegistry::new();
        registry.register(Arc::new(TestProvider));

        let results = registry.search("demo", 10);
        assert!(!results.is_empty());
    }

    #[test]
    fn test_registry_case_insensitive() {
        let mut registry = SettingsRegistry::new();
        registry.register(Arc::new(TestProvider));

        let results = registry.search("TEST", 10);
        assert!(!results.is_empty());
    }
}
