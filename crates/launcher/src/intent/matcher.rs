//! Intent matching engine using FST.
//!
//! Builds a finite state transducer from intent patterns for O(n) matching
//! where n is the length of the query.

use fst::{IntoStreamer, Map, MapBuilder};
use once_cell::sync::Lazy;
use std::collections::HashMap;

use super::patterns::{IntentPattern, PATTERNS};
use super::types::{Intent, IntentMatch};

/// The compiled FST map: trigger phrase → pattern index.
static INTENT_FST: Lazy<IntentMatcher> = Lazy::new(IntentMatcher::build);

/// Intent matcher powered by FST.
pub struct IntentMatcher {
    fst: Map<Vec<u8>>,
    pattern_map: HashMap<u64, &'static IntentPattern>,
}

impl IntentMatcher {
    /// Build the FST from all registered patterns.
    fn build() -> Self {
        let mut entries: Vec<(String, u64)> = Vec::new();
        let mut pattern_map: HashMap<u64, &'static IntentPattern> = HashMap::new();

        for (idx, pattern) in PATTERNS.iter().enumerate() {
            let pattern_idx = idx as u64;
            pattern_map.insert(pattern_idx, pattern);

            for trigger in pattern.triggers {
                entries.push((trigger.to_lowercase(), pattern_idx));
            }
        }

        // FST requires sorted, deduplicated keys
        entries.sort_by(|a, b| a.0.cmp(&b.0));
        entries.dedup_by(|a, b| a.0 == b.0);

        // Build the FST
        let mut builder = MapBuilder::memory();
        for (key, value) in &entries {
            builder.insert(key.as_bytes(), *value).ok();
        }

        let fst_bytes = builder.into_inner().unwrap();
        let fst = Map::new(fst_bytes).unwrap();

        Self { fst, pattern_map }
    }

    /// Get the global intent matcher instance.
    pub fn global() -> &'static Self {
        &INTENT_FST
    }

    /// Match a query against registered patterns.
    ///
    /// Returns the best matching intent with confidence score.
    pub fn match_query(&self, query: &str) -> IntentMatch {
        let normalized = query.to_lowercase();
        let words: Vec<&str> = normalized.split_whitespace().collect();

        if words.is_empty() {
            return IntentMatch::search("");
        }

        // Strategy 1: Try matching the first word
        if let Some(m) = self.try_match_word(&words[0], &words[1..]) {
            return m;
        }

        // Strategy 2: Try matching first two words as a phrase
        if words.len() >= 2 {
            let phrase = format!("{} {}", words[0], words[1]);
            if let Some(m) = self.try_match_word(&phrase, &words[2..]) {
                return m;
            }
        }

        // Strategy 3: Look for any matching word in the query
        for (i, word) in words.iter().enumerate() {
            if let Some(m) = self.try_match_word(word, &words[i + 1..]) {
                // Lower confidence for non-first-word matches
                return IntentMatch {
                    confidence: m.confidence * 0.8,
                    ..m
                };
            }
        }

        // No match - return as raw search
        IntentMatch::search(query)
    }

    fn try_match_word(&self, word: &str, remaining_words: &[&str]) -> Option<IntentMatch> {
        let output = self.fst.get(word.as_bytes())?;
        let pattern = self.pattern_map.get(&output)?;

        // For patterns that consume the next word (e.g., "new pass", "go to settings"):
        // - The consumed word is passed to the intent builder
        // - Everything after becomes the remaining query
        let (intent_input, remaining) = if pattern.consumes_next_word && !remaining_words.is_empty()
        {
            (
                remaining_words[0].to_string(),
                remaining_words[1..].join(" "),
            )
        } else {
            let joined = remaining_words.join(" ");
            (joined.clone(), joined)
        };

        let intent = (pattern.intent_builder)(&intent_input);

        // Calculate confidence based on how specific the match is
        let confidence = match &intent {
            Intent::Search(s) if s.entity_type.is_some() || !s.filters.is_empty() => 0.95,
            Intent::Create(_) => 0.95,
            Intent::Action(_) => 0.9,
            Intent::Navigate(_) => 0.9,
            Intent::Help => 1.0,
            Intent::Search(_) => 0.7,
            Intent::Unknown => 0.5,
        };

        Some(IntentMatch::new(intent, confidence, remaining))
    }

    /// Get suggestions for partial input.
    pub fn suggest(&self, prefix: &str) -> Vec<String> {
        let normalized = prefix.to_lowercase();
        let mut suggestions = Vec::new();

        // Use FST range query for prefix matching
        let stream = self.fst.range().ge(normalized.as_bytes()).into_stream();

        use fst::Streamer;
        let mut stream = stream;
        while let Some((key, _)) = stream.next() {
            let key_str = String::from_utf8_lossy(key);
            if key_str.starts_with(&normalized) {
                suggestions.push(key_str.into_owned());
                if suggestions.len() >= 5 {
                    break;
                }
            } else {
                break;
            }
        }

        suggestions
    }
}

/// Match a query and return the detected intent.
pub fn detect_intent(query: &str) -> IntentMatch {
    IntentMatcher::global().match_query(query)
}

/// Get intent suggestions for a prefix.
pub fn suggest_intents(prefix: &str) -> Vec<String> {
    IntentMatcher::global().suggest(prefix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_show_units() {
        let result = detect_intent("show units");
        match result.intent {
            Intent::Search(s) => {
                assert_eq!(s.entity_type, Some("unit".to_string()));
            }
            _ => panic!("Expected Search intent"),
        }
        assert!(result.confidence > 0.7);
    }

    #[test]
    fn test_active_users() {
        let result = detect_intent("active users");
        match result.intent {
            Intent::Search(s) => {
                assert_eq!(s.entity_type, Some("person".to_string()));
                assert!(!s.filters.is_empty());
            }
            _ => panic!("Expected Search intent with filters"),
        }
    }

    #[test]
    fn test_new_product() {
        let result = detect_intent("new product");
        match result.intent {
            Intent::Create(c) => {
                assert_eq!(c.entity_type, "product");
            }
            _ => panic!("Expected Create intent, got {:?}", result.intent),
        }
    }

    #[test]
    fn test_help() {
        let result = detect_intent("help");
        assert!(matches!(result.intent, Intent::Help));
        assert_eq!(result.confidence, 1.0);
    }

    #[test]
    fn test_raw_search() {
        let result = detect_intent("john smith");
        match result.intent {
            Intent::Search(s) => {
                assert!(s.entity_type.is_none());
            }
            _ => panic!("Expected raw Search intent"),
        }
    }

    #[test]
    fn test_find_john() {
        let result = detect_intent("find john");
        match result.intent {
            Intent::Search(_) => {
                assert_eq!(result.remaining_query, "john");
            }
            _ => panic!("Expected Search intent"),
        }
    }

    #[test]
    fn test_go_to_settings() {
        let result = detect_intent("go to settings");
        match result.intent {
            Intent::Navigate(n) => {
                assert!(matches!(
                    n.destination,
                    super::super::types::NavigationDestination::Settings
                ));
            }
            _ => panic!("Expected Navigate intent"),
        }
    }

    #[test]
    fn test_suggestions() {
        let suggestions = suggest_intents("sho");
        assert!(suggestions.contains(&"show".to_string()));
    }
}
