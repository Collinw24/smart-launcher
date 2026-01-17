//! Entity relationship definitions for prefetching.
//!
//! Defines which entities to prefetch when a given entity is accessed.
//! Implement `get_related_entities` for your domain.

use sqlx::PgPool;
use std::collections::HashMap;

use crate::search::SearchResult;

/// Fetch related entities for prefetching.
/// Returns entities that the user is likely to search for next.
///
/// This is a stub - implement for your domain by matching on entity_type
/// and querying your database for related entities.
///
/// ## Example Implementation
///
/// ```ignore
/// pub async fn get_related_entities(
///     pool: &PgPool,
///     scope_id: &str,
///     entity_type: &str,
///     entity_id: &str,
/// ) -> Vec<SearchResult> {
///     match entity_type {
///         "order" => get_order_relations(pool, scope_id, entity_id).await,
///         "customer" => get_customer_relations(pool, scope_id, entity_id).await,
///         _ => vec![],
///     }
/// }
/// ```
pub async fn get_related_entities(
    _pool: &PgPool,
    _scope_id: &str,
    entity_type: &str,
    entity_id: &str,
) -> Vec<SearchResult> {
    tracing::debug!(
        entity_type = %entity_type,
        entity_id = %entity_id,
        "get_related_entities: no-op (override for your domain)"
    );

    vec![]
}

/// Helper to create a SearchResult for a related entity.
pub fn make_related_result(
    id: String,
    entity_type: &str,
    title: String,
    subtitle: Option<String>,
    icon: &str,
    href: String,
    relation: &str,
) -> SearchResult {
    SearchResult {
        id,
        entity_type: entity_type.to_string(),
        title,
        subtitle,
        icon: icon.to_string(),
        href,
        score: 0.85,
        match_reason: Some(format!("related:{}", relation)),
        deep_paths: vec![],
        context_hint: Some(relation.to_string()),
        metadata: HashMap::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_make_related_result() {
        let result = make_related_result(
            "123".to_string(),
            "order",
            "Order #123".to_string(),
            None,
            "shopping-cart",
            "/orders/123".to_string(),
            "customer",
        );

        assert_eq!(result.id, "123");
        assert_eq!(result.entity_type, "order");
        assert!(result.match_reason.unwrap().contains("related"));
    }
}
