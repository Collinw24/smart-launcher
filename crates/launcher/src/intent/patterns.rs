//! Intent pattern definitions.
//!
//! Defines the vocabulary of trigger words/phrases that map to intents.
//! These patterns are compiled into an FST for fast matching.

use super::types::{
    ActionIntent, CreateIntent, Intent, NavigateIntent, NavigationDestination, SearchFilter,
    SearchIntent,
};

/// A pattern that triggers an intent.
#[derive(Debug, Clone)]
pub struct IntentPattern {
    pub triggers: &'static [&'static str],
    pub intent_builder: fn(remaining: &str) -> Intent,
    pub consumes_next_word: bool,
}

/// All registered intent patterns.
pub static PATTERNS: &[IntentPattern] = &[
    // ==========================================================================
    // SEARCH PATTERNS - "show", "find", "list", "search"
    // ==========================================================================
    IntentPattern {
        triggers: &["show", "list", "find", "search", "get", "view", "display"],
        intent_builder: |remaining| {
            let search = parse_search_modifiers(remaining);
            Intent::Search(search)
        },
        consumes_next_word: false,
    },
    // ==========================================================================
    // TYPE-SPECIFIC SEARCH - common entity type keywords
    // ==========================================================================
    IntentPattern {
        triggers: &["units", "unit", "apartments", "apt", "apts"],
        intent_builder: |_| Intent::Search(SearchIntent::typed("unit")),
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &[
            "users",
            "user",
            "people",
            "person",
            "persons",
            "customers",
            "customer",
        ],
        intent_builder: |_| Intent::Search(SearchIntent::typed("person")),
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["products", "product", "items", "item"],
        intent_builder: |_| Intent::Search(SearchIntent::typed("product")),
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["orders", "order", "transactions", "transaction"],
        intent_builder: |_| Intent::Search(SearchIntent::typed("order")),
        consumes_next_word: false,
    },
    // ==========================================================================
    // FILTER PATTERNS - "active", "recent", "overdue", etc.
    // ==========================================================================
    IntentPattern {
        triggers: &["active"],
        intent_builder: |remaining| {
            let mut intent = parse_search_modifiers(remaining);
            intent.filters.push(SearchFilter::Status {
                value: "active".to_string(),
            });
            Intent::Search(intent)
        },
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["overdue", "late"],
        intent_builder: |remaining| {
            let mut intent = parse_search_modifiers(remaining);
            intent.filters.push(SearchFilter::Overdue);
            Intent::Search(intent)
        },
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["recent", "recently", "latest"],
        intent_builder: |remaining| {
            let mut intent = parse_search_modifiers(remaining);
            intent.filters.push(SearchFilter::Recent);
            Intent::Search(intent)
        },
        consumes_next_word: false,
    },
    // ==========================================================================
    // CREATE PATTERNS - "new", "create", "add"
    // ==========================================================================
    IntentPattern {
        triggers: &["new", "create", "add", "register"],
        intent_builder: |remaining| {
            if let Some(entity_type) = parse_entity_type(remaining) {
                Intent::Create(CreateIntent::new(entity_type))
            } else {
                Intent::Search(SearchIntent::default().with_filter(SearchFilter::Recent))
            }
        },
        consumes_next_word: true,
    },
    // ==========================================================================
    // ACTION PATTERNS - specific actions
    // ==========================================================================
    IntentPattern {
        triggers: &["delete", "remove", "cancel"],
        intent_builder: |remaining| {
            Intent::Action(ActionIntent::new("delete").with_target(remaining.to_string()))
        },
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["update", "edit", "modify"],
        intent_builder: |remaining| {
            Intent::Action(ActionIntent::new("update").with_target(remaining.to_string()))
        },
        consumes_next_word: false,
    },
    // ==========================================================================
    // NAVIGATION PATTERNS - "go to", "open"
    // ==========================================================================
    IntentPattern {
        triggers: &["go to", "goto", "open", "navigate to", "nav"],
        intent_builder: |remaining| {
            let dest = parse_navigation_destination(remaining);
            Intent::Navigate(NavigateIntent::to(dest))
        },
        consumes_next_word: true,
    },
    IntentPattern {
        triggers: &["dashboard", "home", "main"],
        intent_builder: |_| Intent::Navigate(NavigateIntent::to(NavigationDestination::Dashboard)),
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["settings", "config", "configuration", "preferences"],
        intent_builder: |_| Intent::Navigate(NavigateIntent::to(NavigationDestination::Settings)),
        consumes_next_word: false,
    },
    // ==========================================================================
    // HELP PATTERNS
    // ==========================================================================
    IntentPattern {
        triggers: &["help", "?", "commands", "what can", "how do"],
        intent_builder: |_| Intent::Help,
        consumes_next_word: false,
    },
];

fn parse_search_modifiers(text: &str) -> SearchIntent {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();

    let mut intent = SearchIntent::default();

    for word in &words {
        if let Some(entity_type) = word_to_entity_type(word) {
            intent.entity_type = Some(entity_type);
        }

        match *word {
            "overdue" | "late" => {
                intent.filters.push(SearchFilter::Overdue);
            }
            "recent" | "latest" => {
                intent.filters.push(SearchFilter::Recent);
            }
            "active" => {
                intent.filters.push(SearchFilter::Status {
                    value: "active".to_string(),
                });
            }
            _ => {}
        }
    }

    intent
}

fn parse_entity_type(text: &str) -> Option<String> {
    let first_word = text.split_whitespace().next()?;
    word_to_entity_type(first_word)
}

fn word_to_entity_type(word: &str) -> Option<String> {
    match word.to_lowercase().as_str() {
        "unit" | "units" | "apartment" | "apartments" | "apt" | "apts" => Some("unit".to_string()),
        "user" | "users" | "person" | "people" | "customer" | "customers" => {
            Some("person".to_string())
        }
        "product" | "products" | "item" | "items" => Some("product".to_string()),
        "order" | "orders" | "transaction" | "transactions" => Some("order".to_string()),
        "document" | "documents" | "file" | "files" => Some("document".to_string()),
        _ => None,
    }
}

fn parse_navigation_destination(text: &str) -> NavigationDestination {
    let lower = text.to_lowercase();
    let first_word = lower.split_whitespace().next().unwrap_or("");

    match first_word {
        "dashboard" | "home" | "main" => NavigationDestination::Dashboard,
        "settings" | "config" | "preferences" => NavigationDestination::Settings,
        _ => NavigationDestination::Custom(text.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_search_modifiers() {
        let intent = parse_search_modifiers("active users");
        assert_eq!(intent.entity_type, Some("person".to_string()));
        assert!(intent
            .filters
            .iter()
            .any(|f| matches!(f, SearchFilter::Status { value } if value == "active")));
    }

    #[test]
    fn test_word_to_entity_type() {
        assert_eq!(word_to_entity_type("units"), Some("unit".to_string()));
        assert_eq!(word_to_entity_type("users"), Some("person".to_string()));
        assert_eq!(word_to_entity_type("xyz"), None);
    }
}
