//! Result grouping for search results.
//!
//! Groups results by entity type when there are many results,
//! showing a preview of each group to prevent overwhelming the UI.

use serde::Serialize;
use std::collections::HashMap;

use super::models::SearchResult;

#[derive(Debug, Serialize)]
pub struct ResultGroup {
    pub entity_type: String,
    pub label: String,
    pub count: usize,
    pub preview: Vec<SearchResult>,
}

#[derive(Debug, Serialize)]
pub struct GroupedResults {
    pub groups: Vec<ResultGroup>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ungrouped: Vec<SearchResult>,
    pub is_grouped: bool,
}

pub fn plural_label(entity_type: &str) -> String {
    match entity_type {
        "unit" => "Units".to_string(),
        "person" => "People".to_string(),
        "product" => "Products".to_string(),
        "order" => "Orders".to_string(),
        "document" => "Documents".to_string(),
        "setting" => "Settings".to_string(),
        "command" => "Commands".to_string(),
        _ => {
            let mut s = entity_type.to_string();
            s.push('s');
            s
        }
    }
}

pub fn group_results(results: Vec<SearchResult>, threshold: usize) -> GroupedResults {
    if results.len() <= threshold {
        return GroupedResults {
            groups: vec![],
            ungrouped: results,
            is_grouped: false,
        };
    }

    let mut by_type: HashMap<String, Vec<SearchResult>> = HashMap::new();
    for result in results {
        by_type
            .entry(result.entity_type.clone())
            .or_default()
            .push(result);
    }

    let mut groups: Vec<ResultGroup> = by_type
        .into_iter()
        .map(|(entity_type, mut items)| {
            items.sort_by(|a, b| {
                b.score
                    .partial_cmp(&a.score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });

            ResultGroup {
                label: plural_label(&entity_type),
                entity_type,
                count: items.len(),
                preview: items.into_iter().take(3).collect(),
            }
        })
        .collect();

    groups.sort_by(|a, b| b.count.cmp(&a.count));

    GroupedResults {
        groups,
        ungrouped: vec![],
        is_grouped: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn make_result(entity_type: &str, score: f64) -> SearchResult {
        SearchResult {
            id: "test".to_string(),
            entity_type: entity_type.to_string(),
            title: "Test".to_string(),
            subtitle: None,
            icon: "file".to_string(),
            href: "/test".to_string(),
            score,
            match_reason: None,
            deep_paths: vec![],
            context_hint: None,
            metadata: HashMap::new(),
        }
    }

    #[test]
    fn test_no_grouping_below_threshold() {
        let results = vec![make_result("unit", 0.9), make_result("person", 0.8)];

        let grouped = group_results(results, 10);
        assert!(!grouped.is_grouped);
        assert_eq!(grouped.ungrouped.len(), 2);
        assert!(grouped.groups.is_empty());
    }

    #[test]
    fn test_grouping_above_threshold() {
        let results: Vec<SearchResult> = (0..15)
            .map(|i| {
                let entity_type = if i < 8 { "unit" } else { "person" };
                make_result(entity_type, 0.9 - (i as f64 * 0.01))
            })
            .collect();

        let grouped = group_results(results, 10);
        assert!(grouped.is_grouped);
        assert_eq!(grouped.groups.len(), 2);
        assert!(grouped.ungrouped.is_empty());

        let unit_group = grouped.groups.iter().find(|g| g.entity_type == "unit");
        assert!(unit_group.is_some());
        assert_eq!(unit_group.unwrap().count, 8);
        assert_eq!(unit_group.unwrap().preview.len(), 3);
    }
}
