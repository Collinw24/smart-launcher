//! Integration tests for the settings registry.

use launcher::settings::{SearchableSetting, SettingsProvider, SettingsRegistry};
use std::sync::Arc;

#[derive(Debug)]
struct ModuleASettings;

static MODULE_A_SETTINGS: &[SearchableSetting] = &[
    SearchableSetting {
        key: "module_a.setting1",
        label: "Module A Setting 1",
        description: "First setting for module A",
        keywords: &["first", "config"],
        module_id: "module_a",
        module_name: "Module A",
        section_id: "general",
        section_title: "General",
        href: "/settings#module_a.setting1",
    },
    SearchableSetting {
        key: "module_a.setting2",
        label: "Module A Setting 2",
        description: "Second setting for module A",
        keywords: &["second", "option"],
        module_id: "module_a",
        module_name: "Module A",
        section_id: "advanced",
        section_title: "Advanced",
        href: "/settings#module_a.setting2",
    },
];

impl SettingsProvider for ModuleASettings {
    fn module_id(&self) -> &'static str {
        "module_a"
    }

    fn settings(&self) -> &[SearchableSetting] {
        MODULE_A_SETTINGS
    }
}

#[derive(Debug)]
struct ModuleBSettings;

static MODULE_B_SETTINGS: &[SearchableSetting] = &[SearchableSetting {
    key: "module_b.feature",
    label: "Feature Toggle",
    description: "Enable or disable the feature",
    keywords: &["feature", "toggle", "enable"],
    module_id: "module_b",
    module_name: "Module B",
    section_id: "features",
    section_title: "Features",
    href: "/settings#module_b.feature",
}];

impl SettingsProvider for ModuleBSettings {
    fn module_id(&self) -> &'static str {
        "module_b"
    }

    fn settings(&self) -> &[SearchableSetting] {
        MODULE_B_SETTINGS
    }
}

#[test]
fn test_registry_aggregates_providers() {
    let mut registry = SettingsRegistry::new();
    registry.register(Arc::new(ModuleASettings));
    registry.register(Arc::new(ModuleBSettings));

    let all = registry.all_settings();
    assert_eq!(all.len(), 3);
}

#[test]
fn test_search_across_providers() {
    let mut registry = SettingsRegistry::new();
    registry.register(Arc::new(ModuleASettings));
    registry.register(Arc::new(ModuleBSettings));

    let results = registry.search("setting", 10);
    assert_eq!(results.len(), 2);
}

#[test]
fn test_search_by_keyword() {
    let mut registry = SettingsRegistry::new();
    registry.register(Arc::new(ModuleASettings));
    registry.register(Arc::new(ModuleBSettings));

    let results = registry.search("toggle", 10);
    assert_eq!(results.len(), 1);
    assert!(results[0].title.contains("Feature"));
}

#[test]
fn test_search_by_module_name() {
    let mut registry = SettingsRegistry::new();
    registry.register(Arc::new(ModuleASettings));
    registry.register(Arc::new(ModuleBSettings));

    let results = registry.search("Module A", 10);
    assert_eq!(results.len(), 2);
}

#[test]
fn test_search_limit() {
    let mut registry = SettingsRegistry::new();
    registry.register(Arc::new(ModuleASettings));
    registry.register(Arc::new(ModuleBSettings));

    let results = registry.search("module", 1);
    assert_eq!(results.len(), 1);
}

#[test]
fn test_search_case_insensitive() {
    let mut registry = SettingsRegistry::new();
    registry.register(Arc::new(ModuleASettings));

    let results = registry.search("SETTING", 10);
    assert!(!results.is_empty());
}

#[test]
fn test_empty_registry() {
    let registry = SettingsRegistry::new();

    let results = registry.search("anything", 10);
    assert!(results.is_empty());

    let all = registry.all_settings();
    assert!(all.is_empty());
}
