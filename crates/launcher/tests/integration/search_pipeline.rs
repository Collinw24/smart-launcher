//! Integration tests for the search pipeline.

use launcher::SearchRegistry;
use std::sync::Arc;

mod common {
    include!("../common/mod.rs");
}

use common::{mock_provider::MockItem, MockSearchProvider};

fn create_registry_with_data() -> SearchRegistry {
    let products = MockSearchProvider::new("products", vec!["product"]).with_items(vec![
        MockItem {
            id: "prod-1".to_string(),
            entity_type: "product".to_string(),
            title: "Widget Pro".to_string(),
            keywords: vec!["widget".to_string(), "pro".to_string()],
        },
        MockItem {
            id: "prod-2".to_string(),
            entity_type: "product".to_string(),
            title: "Gadget Basic".to_string(),
            keywords: vec!["gadget".to_string(), "basic".to_string()],
        },
    ]);

    let orders = MockSearchProvider::new("orders", vec!["order"]).with_items(vec![MockItem {
        id: "ord-1".to_string(),
        entity_type: "order".to_string(),
        title: "Order #1001".to_string(),
        keywords: vec!["1001".to_string()],
    }]);

    let mut registry = SearchRegistry::new();
    registry.register(Arc::new(products));
    registry.register(Arc::new(orders));
    registry
}

#[test]
fn test_registry_creation() {
    let registry = create_registry_with_data();
    assert!(registry.provider_count() >= 2);
}

#[test]
fn test_entity_types_collected() {
    let registry = create_registry_with_data();
    let types = registry.entity_types();
    assert!(types.contains(&"product".to_string()));
    assert!(types.contains(&"order".to_string()));
}
