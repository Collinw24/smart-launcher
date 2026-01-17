//! Integration tests for the ranking algorithm.

use launcher::search::{
    apply_ranking, quick_rank, RankingContext, RankingWeights, SearchResult, UserRole,
};
use std::collections::HashMap;

fn make_result(id: &str, entity_type: &str, match_reason: &str) -> SearchResult {
    SearchResult {
        id: id.to_string(),
        entity_type: entity_type.to_string(),
        title: format!("Test {}", id),
        subtitle: None,
        icon: "file".to_string(),
        href: format!("/{}/{}", entity_type, id),
        score: 0.0,
        match_reason: Some(match_reason.to_string()),
        deep_paths: vec![],
        context_hint: None,
        metadata: HashMap::new(),
    }
}

#[test]
fn test_frecency_affects_ranking() {
    let results = vec![
        make_result("a", "product", "contains"),
        make_result("b", "product", "contains"),
        make_result("c", "product", "contains"),
    ];

    let mut frecency = HashMap::new();
    frecency.insert("b".to_string(), 1.0);
    frecency.insert("c".to_string(), 0.5);

    let ranked = quick_rank(results, &frecency);

    assert_eq!(ranked[0].id, "b");
    assert_eq!(ranked[1].id, "c");
    assert_eq!(ranked[2].id, "a");
}

#[test]
fn test_match_type_affects_ranking() {
    let results = vec![
        make_result("fuzzy", "product", "fuzzy"),
        make_result("prefix", "product", "prefix"),
        make_result("contains", "product", "contains"),
    ];

    let frecency = HashMap::new();
    let ranked = quick_rank(results, &frecency);

    assert_eq!(ranked[0].id, "prefix");
    assert_eq!(ranked[1].id, "contains");
    assert_eq!(ranked[2].id, "fuzzy");
}

#[test]
fn test_role_preferences() {
    let results = vec![
        make_result("a", "product", "prefix"),
        make_result("b", "order", "prefix"),
    ];

    let mut context = RankingContext::new("sales");
    context.user_role = UserRole::new("sales")
        .with_preference("order", 1.0)
        .with_preference("product", 0.2);

    let weights = RankingWeights::default();
    let ranked = apply_ranking(results, &context, &weights);

    assert_eq!(ranked[0].id, "b");
    assert_eq!(ranked[1].id, "a");
}

#[test]
fn test_trending_boost() {
    let results = vec![
        make_result("a", "product", "contains"),
        make_result("b", "product", "contains"),
    ];

    let mut trending = HashMap::new();
    trending.insert("a".to_string(), 1.0);

    let context = RankingContext::default().with_trending(trending);
    let weights = RankingWeights::default();

    let ranked = apply_ranking(results, &context, &weights);

    assert_eq!(ranked[0].id, "a");
}

#[test]
fn test_combined_signals() {
    let results = vec![
        make_result("a", "product", "contains"),
        make_result("b", "product", "prefix"),
        make_result("c", "order", "prefix"),
    ];

    let mut frecency = HashMap::new();
    frecency.insert("a".to_string(), 0.8);

    let mut trending = HashMap::new();
    trending.insert("c".to_string(), 0.5);

    let context = RankingContext::new("admin")
        .with_frecency(frecency)
        .with_trending(trending);

    let weights = RankingWeights::default();
    let ranked = apply_ranking(results, &context, &weights);

    assert!(!ranked.is_empty());
    assert!(ranked[0].score > ranked[1].score);
}
