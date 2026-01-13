//! Result grouping for search results.
//!
//! Groups results by entity type when there are many results,
//! showing a preview of each group to prevent overwhelming the UI.

use serde::Serialize;
use std::collections::HashMap;

use super::models::{EntityType, SearchResult};

#[derive(Debug, Serialize)]
pub struct ResultGroup {
    pub entity_type: EntityType,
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

impl EntityType {
    pub fn plural_label(&self) -> &'static str {
        match self {
            EntityType::Unit => "Units",
            EntityType::Person => "People",
            EntityType::Vehicle => "Vehicles",
            EntityType::Pass => "Passes",
            EntityType::GuestPass => "Guest Passes",
            EntityType::Setting => "Settings",
            EntityType::Command => "Commands",
            EntityType::Lease => "Leases",
            EntityType::TeamMember => "Team Members",
            EntityType::Prospect => "Prospects",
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

    let mut by_type: HashMap<EntityType, Vec<SearchResult>> = HashMap::new();
    for result in results {
        by_type.entry(result.entity_type).or_default().push(result);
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
                entity_type,
                label: entity_type.plural_label().to_string(),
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

    fn make_result(entity_type: EntityType, score: f64) -> SearchResult {
        SearchResult {
            id: "test".to_string(),
            entity_type,
            title: "Test".to_string(),
            subtitle: None,
            icon: entity_type.icon(),
            href: "/test".to_string(),
            score,
            match_reason: None,
            deep_paths: vec![],
            context_hint: None,
        }
    }

    #[test]
    fn test_no_grouping_below_threshold() {
        let results = vec![
            make_result(EntityType::Unit, 0.9),
            make_result(EntityType::Person, 0.8),
        ];

        let grouped = group_results(results, 10);
        assert!(!grouped.is_grouped);
        assert_eq!(grouped.ungrouped.len(), 2);
        assert!(grouped.groups.is_empty());
    }

    #[test]
    fn test_grouping_above_threshold() {
        let results: Vec<SearchResult> = (0..15)
            .map(|i| {
                let entity_type = if i < 8 {
                    EntityType::Unit
                } else {
                    EntityType::Person
                };
                make_result(entity_type, 0.9 - (i as f64 * 0.01))
            })
            .collect();

        let grouped = group_results(results, 10);
        assert!(grouped.is_grouped);
        assert_eq!(grouped.groups.len(), 2);
        assert!(grouped.ungrouped.is_empty());

        let unit_group = grouped.groups.iter().find(|g| g.entity_type == EntityType::Unit);
        assert!(unit_group.is_some());
        assert_eq!(unit_group.unwrap().count, 8);
        assert_eq!(unit_group.unwrap().preview.len(), 3);
    }
}
