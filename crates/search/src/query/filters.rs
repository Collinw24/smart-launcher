//! Search filters for refining query results.

use std::collections::HashSet;

/// Filter for entity types to include in search results.
#[derive(Debug, Clone, Default)]
pub struct EntityFilter {
    /// Entity types to include (empty = all types)
    include: HashSet<String>,
    /// Entity types to exclude
    exclude: HashSet<String>,
}

impl EntityFilter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Include only specific entity types.
    pub fn include(mut self, entity_type: impl Into<String>) -> Self {
        self.include.insert(entity_type.into());
        self
    }

    /// Exclude specific entity types.
    pub fn exclude(mut self, entity_type: impl Into<String>) -> Self {
        self.exclude.insert(entity_type.into());
        self
    }

    /// Check if an entity type passes the filter.
    pub fn matches(&self, entity_type: &str) -> bool {
        // If exclude list has it, reject
        if self.exclude.contains(entity_type) {
            return false;
        }

        // If include list is empty, accept all (except excluded)
        if self.include.is_empty() {
            return true;
        }

        // Otherwise, must be in include list
        self.include.contains(entity_type)
    }

    /// Get the include set for query building.
    pub fn included_types(&self) -> &HashSet<String> {
        &self.include
    }
}

/// Combined search filters.
#[derive(Debug, Clone, Default)]
pub struct SearchFilters {
    /// Entity type filter
    pub entity_filter: EntityFilter,
    /// Keyword filters (e.g., status=active)
    pub keywords: Vec<(String, String)>,
    /// Minimum score threshold
    pub min_score: Option<f32>,
    /// Maximum results to return
    pub limit: Option<usize>,
}

impl SearchFilters {
    pub fn new() -> Self {
        Self::default()
    }

    /// Filter by entity type.
    pub fn entity_type(mut self, entity_type: impl Into<String>) -> Self {
        self.entity_filter = self.entity_filter.include(entity_type);
        self
    }

    /// Exclude entity type.
    pub fn exclude_type(mut self, entity_type: impl Into<String>) -> Self {
        self.entity_filter = self.entity_filter.exclude(entity_type);
        self
    }

    /// Add keyword filter.
    pub fn keyword(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.keywords.push((key.into(), value.into()));
        self
    }

    /// Set minimum score threshold.
    pub fn min_score(mut self, score: f32) -> Self {
        self.min_score = Some(score);
        self
    }

    /// Set maximum results.
    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entity_filter_include() {
        let filter = EntityFilter::new().include("unit").include("person");

        assert!(filter.matches("unit"));
        assert!(filter.matches("person"));
        assert!(!filter.matches("vehicle"));
    }

    #[test]
    fn test_entity_filter_exclude() {
        let filter = EntityFilter::new().exclude("vehicle");

        assert!(filter.matches("unit"));
        assert!(filter.matches("person"));
        assert!(!filter.matches("vehicle"));
    }

    #[test]
    fn test_entity_filter_include_and_exclude() {
        let filter = EntityFilter::new()
            .include("unit")
            .include("person")
            .exclude("person");

        assert!(filter.matches("unit"));
        assert!(!filter.matches("person")); // exclude takes precedence
        assert!(!filter.matches("vehicle"));
    }

    #[test]
    fn test_search_filters_builder() {
        let filters = SearchFilters::new()
            .entity_type("unit")
            .keyword("status", "vacant")
            .min_score(0.5)
            .limit(10);

        assert!(filters.entity_filter.matches("unit"));
        assert!(!filters.entity_filter.matches("person"));
        assert_eq!(
            filters.keywords,
            vec![("status".to_string(), "vacant".to_string())]
        );
        assert_eq!(filters.min_score, Some(0.5));
        assert_eq!(filters.limit, Some(10));
    }
}
