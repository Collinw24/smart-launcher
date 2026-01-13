//! Entity extraction from natural language queries.
//!
//! Extracts references to specific entities (units, people) from query text
//! to improve search targeting.

use crate::search::EntityType;
use once_cell::sync::Lazy;
use regex::Regex;

/// An extracted entity reference from the query.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedEntity {
    pub entity_type: EntityType,
    pub reference: String,
    pub confidence: f32,
    pub span: (usize, usize),
}

/// Result of entity extraction on a query.
#[derive(Debug, Clone, Default)]
pub struct ExtractionResult {
    pub entities: Vec<ExtractedEntity>,
    pub remaining_query: String,
}

impl ExtractionResult {
    pub fn primary(&self) -> Option<&ExtractedEntity> {
        self.entities.first()
    }

    pub fn by_type(&self, entity_type: EntityType) -> Option<&ExtractedEntity> {
        self.entities.iter().find(|e| e.entity_type == entity_type)
    }
}

// Regex patterns for entity extraction
static UNIT_PATTERNS: Lazy<Vec<(Regex, f32)>> = Lazy::new(|| {
    vec![
        // "unit 204", "unit #204", "Unit 204B"
        (Regex::new(r"(?i)\bunit\s*#?\s*([a-z]?\d+[a-z]?)\b").unwrap(), 0.95),
        // "apt 204", "apt. 3B", "apartment 101"
        (Regex::new(r"(?i)\b(?:apt\.?|apartment)\s*#?\s*([a-z]?\d+[a-z]?)\b").unwrap(), 0.95),
        // "#204", "#3B" (explicit unit marker)
        (Regex::new(r"(?i)\B#([a-z]?\d+[a-z]?)\b").unwrap(), 0.85),
        // Standalone unit numbers at word boundaries: "204", "3B", "101A"
        // Lower confidence since could be other things
        (Regex::new(r"(?i)\b([a-z]?\d{1,4}[a-z]?)\b").unwrap(), 0.6),
    ]
});

// Common first names for person detection (subset for fast matching)
static COMMON_NAMES: Lazy<std::collections::HashSet<&'static str>> = Lazy::new(|| {
    [
        "john", "james", "robert", "michael", "william", "david", "richard", "joseph",
        "thomas", "charles", "mary", "patricia", "jennifer", "linda", "elizabeth",
        "barbara", "susan", "jessica", "sarah", "karen", "nancy", "lisa", "betty",
        "chris", "alex", "sam", "taylor", "jordan", "casey", "morgan", "riley",
        "mike", "joe", "bob", "bill", "jim", "tom", "dan", "dave", "steve", "matt",
        "jen", "kate", "amy", "anna", "emma", "olivia", "sophia", "mia", "emily",
    ]
    .into_iter()
    .collect()
});

/// Extract entities from a query string.
pub fn extract_entities(query: &str) -> ExtractionResult {
    let mut entities = Vec::new();
    let mut used_spans: Vec<(usize, usize)> = Vec::new();

    // Extract unit references
    for (pattern, confidence) in UNIT_PATTERNS.iter() {
        for cap in pattern.captures_iter(query) {
            if let (Some(full_match), Some(number_match)) = (cap.get(0), cap.get(1)) {
                // Use the full match span for removal (e.g., "unit 204")
                // but store just the number as the reference
                let removal_span = (full_match.start(), full_match.end());

                // Skip if this span overlaps with an already-extracted entity
                if used_spans.iter().any(|&(s, e)| spans_overlap(removal_span, (s, e))) {
                    continue;
                }

                // Skip pure numbers that are likely not unit numbers
                let reference = number_match.as_str().to_string();
                if is_likely_not_unit(&reference) {
                    continue;
                }

                entities.push(ExtractedEntity {
                    entity_type: EntityType::Unit,
                    reference,
                    confidence: *confidence,
                    span: removal_span,
                });
                used_spans.push(removal_span);
            }
        }
    }

    // Extract person names (capitalized words that look like names)
    let name_entities = extract_person_names(query, &used_spans);
    for entity in name_entities {
        if !used_spans.iter().any(|&(s, e)| spans_overlap(entity.span, (s, e))) {
            used_spans.push(entity.span);
            entities.push(entity);
        }
    }

    // Sort by confidence (highest first)
    entities.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap());

    // Build remaining query by removing extracted entities
    let remaining = build_remaining_query(query, &used_spans);

    ExtractionResult {
        entities,
        remaining_query: remaining,
    }
}

fn extract_person_names(query: &str, used_spans: &[(usize, usize)]) -> Vec<ExtractedEntity> {
    let mut names = Vec::new();

    // Find capitalized words that might be names
    let words: Vec<(usize, &str)> = query
        .match_indices(|c: char| c.is_alphabetic())
        .filter_map(|(i, _)| {
            let end = query[i..].find(|c: char| !c.is_alphabetic()).unwrap_or(query.len() - i);
            let word = &query[i..i + end];
            if word.len() >= 2 {
                Some((i, word))
            } else {
                None
            }
        })
        .collect();

    // Look for capitalized words or known names
    for (idx, word) in &words {
        let span = (*idx, idx + word.len());

        if used_spans.iter().any(|&(s, e)| spans_overlap(span, (s, e))) {
            continue;
        }

        let lower = word.to_lowercase();
        let first_char = word.chars().next().unwrap();

        // Skip common intent trigger words
        if is_intent_keyword(&lower) {
            continue;
        }

        let confidence = if COMMON_NAMES.contains(lower.as_str()) {
            // Known common name
            0.85
        } else if first_char.is_uppercase() && word.len() >= 3 {
            // Capitalized word, might be a name
            0.65
        } else {
            continue;
        };

        names.push(ExtractedEntity {
            entity_type: EntityType::Person,
            reference: word.to_string(),
            confidence,
            span,
        });
    }

    names
}

fn spans_overlap(a: (usize, usize), b: (usize, usize)) -> bool {
    a.0 < b.1 && b.0 < a.1
}

fn is_likely_not_unit(reference: &str) -> bool {
    // Single digit is rarely a unit
    if reference.len() == 1 && reference.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }

    // Years (1900-2099) are not units
    if let Ok(n) = reference.parse::<u32>() {
        if (1900..=2099).contains(&n) {
            return true;
        }
    }

    false
}

fn is_intent_keyword(word: &str) -> bool {
    matches!(
        word,
        "show" | "find" | "search" | "list" | "get" | "view" | "display" |
        "new" | "create" | "add" | "register" |
        "go" | "to" | "open" | "navigate" |
        "units" | "unit" | "residents" | "resident" | "people" | "person" |
        "vehicles" | "vehicle" | "cars" | "car" | "passes" | "pass" |
        "leases" | "lease" | "team" | "staff" | "members" |
        "vacant" | "occupied" | "active" | "expired" | "recent" | "overdue" |
        "help" | "settings" | "dashboard" | "parking" | "leasing" | "reports" |
        "the" | "in" | "for" | "at" | "from" | "with" | "near" | "of" | "and" | "or"
    )
}

fn build_remaining_query(query: &str, spans: &[(usize, usize)]) -> String {
    if spans.is_empty() {
        return query.to_string();
    }

    let mut sorted_spans: Vec<_> = spans.to_vec();
    sorted_spans.sort_by_key(|s| s.0);

    let mut result = String::new();
    let mut last_end = 0;

    for (start, end) in sorted_spans {
        if start > last_end {
            result.push_str(&query[last_end..start]);
        }
        last_end = end;
    }

    if last_end < query.len() {
        result.push_str(&query[last_end..]);
    }

    // Clean up extra whitespace
    result.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_unit_explicit() {
        let result = extract_entities("unit 204");
        assert_eq!(result.entities.len(), 1);
        assert_eq!(result.entities[0].entity_type, EntityType::Unit);
        assert_eq!(result.entities[0].reference, "204");
        assert!(result.entities[0].confidence >= 0.9);
    }

    #[test]
    fn test_extract_unit_apt() {
        let result = extract_entities("apt 3B");
        assert_eq!(result.entities.len(), 1);
        assert_eq!(result.entities[0].entity_type, EntityType::Unit);
        assert_eq!(result.entities[0].reference, "3B");
    }

    #[test]
    fn test_extract_unit_hash() {
        let result = extract_entities("show #101");
        let unit = result.by_type(EntityType::Unit);
        assert!(unit.is_some());
        assert_eq!(unit.unwrap().reference, "101");
    }

    #[test]
    fn test_extract_standalone_number() {
        let result = extract_entities("204");
        assert_eq!(result.entities.len(), 1);
        assert_eq!(result.entities[0].reference, "204");
        assert!(result.entities[0].confidence < 0.7); // Lower confidence
    }

    #[test]
    fn test_extract_person_name() {
        let result = extract_entities("find John");
        let person = result.by_type(EntityType::Person);
        assert!(person.is_some());
        assert_eq!(person.unwrap().reference, "John");
    }

    #[test]
    fn test_extract_common_name_lowercase() {
        let result = extract_entities("find john");
        let person = result.by_type(EntityType::Person);
        assert!(person.is_some());
        assert_eq!(person.unwrap().reference, "john");
    }

    #[test]
    fn test_extract_mixed() {
        let result = extract_entities("show John in unit 204");
        assert!(result.by_type(EntityType::Person).is_some());
        assert!(result.by_type(EntityType::Unit).is_some());
    }

    #[test]
    fn test_remaining_query() {
        let result = extract_entities("show unit 204 details");
        assert_eq!(result.remaining_query, "show details");
    }

    #[test]
    fn test_no_false_positive_year() {
        let result = extract_entities("lease from 2024");
        // 2024 should be filtered out as a year, not a unit
        let unit = result.by_type(EntityType::Unit);
        assert!(unit.is_none());
    }

    #[test]
    fn test_skip_intent_keywords() {
        let result = extract_entities("show units");
        // "show" and "units" should not be extracted as person names
        let person = result.by_type(EntityType::Person);
        assert!(person.is_none());
    }
}
