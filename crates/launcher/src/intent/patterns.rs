//! Intent pattern definitions.
//!
//! Defines the vocabulary of trigger words/phrases that map to intents.
//! These patterns are compiled into an FST for fast matching.

use crate::search::EntityType;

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
    // TYPE-SPECIFIC SEARCH - "units", "residents", "vehicles", etc.
    // ==========================================================================
    IntentPattern {
        triggers: &["units", "unit", "apartments", "apt", "apts"],
        intent_builder: |_| Intent::Search(SearchIntent::typed(EntityType::Unit)),
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["residents", "resident", "people", "person", "persons", "tenants", "tenant"],
        intent_builder: |_| Intent::Search(SearchIntent::typed(EntityType::Person)),
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["vehicles", "vehicle", "cars", "car"],
        intent_builder: |_| Intent::Search(SearchIntent::typed(EntityType::Vehicle)),
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["passes", "pass", "parking passes", "parking pass"],
        intent_builder: |_| Intent::Search(SearchIntent::typed(EntityType::Pass)),
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["leases", "lease", "contracts", "contract"],
        intent_builder: |_| Intent::Search(SearchIntent::typed(EntityType::Lease)),
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["team", "staff", "members", "users"],
        intent_builder: |_| Intent::Search(SearchIntent::typed(EntityType::TeamMember)),
        consumes_next_word: false,
    },
    // ==========================================================================
    // FILTER PATTERNS - "vacant", "occupied", "overdue", etc.
    // ==========================================================================
    IntentPattern {
        triggers: &["vacant", "empty", "available", "unoccupied"],
        intent_builder: |_| {
            Intent::Search(
                SearchIntent::typed(EntityType::Unit)
                    .with_filter(SearchFilter::Status { value: "vacant".to_string() }),
            )
        },
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["occupied", "rented", "leased"],
        intent_builder: |_| {
            Intent::Search(
                SearchIntent::typed(EntityType::Unit)
                    .with_filter(SearchFilter::Status { value: "occupied".to_string() }),
            )
        },
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["overdue", "late", "delinquent", "past due"],
        intent_builder: |_| Intent::Search(SearchIntent::default().with_filter(SearchFilter::Overdue)),
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["recent", "recently", "latest"],
        intent_builder: |_| Intent::Search(SearchIntent::default().with_filter(SearchFilter::Recent)),
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["active"],
        intent_builder: |_| {
            Intent::Search(
                SearchIntent::default().with_filter(SearchFilter::Status {
                    value: "active".to_string(),
                }),
            )
        },
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["expired"],
        intent_builder: |_| {
            Intent::Search(
                SearchIntent::typed(EntityType::Pass)
                    .with_filter(SearchFilter::Status { value: "expired".to_string() }),
            )
        },
        consumes_next_word: false,
    },
    // ==========================================================================
    // CREATE PATTERNS - "new", "create", "add"
    // ==========================================================================
    IntentPattern {
        triggers: &["new", "create", "add", "register", "issue"],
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
        triggers: &["revoke", "cancel", "void"],
        intent_builder: |remaining| {
            Intent::Action(ActionIntent::new("revoke").with_target(remaining.to_string()))
        },
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["extend", "renew"],
        intent_builder: |remaining| {
            Intent::Action(ActionIntent::new("extend").with_target(remaining.to_string()))
        },
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["replace"],
        intent_builder: |remaining| {
            Intent::Action(ActionIntent::new("replace").with_target(remaining.to_string()))
        },
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["move out", "moveout", "move-out"],
        intent_builder: |remaining| {
            Intent::Action(ActionIntent::new("move_out").with_target(remaining.to_string()))
        },
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["move in", "movein", "move-in"],
        intent_builder: |remaining| {
            Intent::Action(ActionIntent::new("move_in").with_target(remaining.to_string()))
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
    IntentPattern {
        triggers: &["parking"],
        intent_builder: |_| Intent::Navigate(NavigateIntent::to(NavigationDestination::Parking)),
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["leasing"],
        intent_builder: |_| Intent::Navigate(NavigateIntent::to(NavigationDestination::Leasing)),
        consumes_next_word: false,
    },
    IntentPattern {
        triggers: &["reports", "report", "analytics"],
        intent_builder: |_| Intent::Navigate(NavigateIntent::to(NavigationDestination::Reports)),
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
            "vacant" | "empty" | "available" => {
                intent.filters.push(SearchFilter::Status {
                    value: "vacant".to_string(),
                });
            }
            "occupied" | "rented" => {
                intent.filters.push(SearchFilter::Status {
                    value: "occupied".to_string(),
                });
            }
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
            "expired" => {
                intent.filters.push(SearchFilter::Status {
                    value: "expired".to_string(),
                });
            }
            _ => {}
        }
    }

    intent
}

fn parse_entity_type(text: &str) -> Option<EntityType> {
    let first_word = text.split_whitespace().next()?;
    word_to_entity_type(first_word)
}

fn word_to_entity_type(word: &str) -> Option<EntityType> {
    match word.to_lowercase().as_str() {
        "unit" | "units" | "apartment" | "apartments" | "apt" | "apts" => Some(EntityType::Unit),
        "resident" | "residents" | "person" | "people" | "tenant" | "tenants" => {
            Some(EntityType::Person)
        }
        "vehicle" | "vehicles" | "car" | "cars" => Some(EntityType::Vehicle),
        "pass" | "passes" => Some(EntityType::Pass),
        "guest" | "guests" | "visitor" | "visitors" => Some(EntityType::GuestPass),
        "lease" | "leases" | "contract" | "contracts" => Some(EntityType::Lease),
        "team" | "staff" | "member" | "members" | "user" | "users" => Some(EntityType::TeamMember),
        _ => None,
    }
}

fn parse_navigation_destination(text: &str) -> NavigationDestination {
    let lower = text.to_lowercase();
    let first_word = lower.split_whitespace().next().unwrap_or("");

    match first_word {
        "dashboard" | "home" | "main" => NavigationDestination::Dashboard,
        "settings" | "config" | "preferences" => NavigationDestination::Settings,
        "units" | "apartments" => NavigationDestination::Units,
        "residents" | "people" | "tenants" => NavigationDestination::Residents,
        "parking" | "vehicles" | "passes" => NavigationDestination::Parking,
        "leasing" | "leases" => NavigationDestination::Leasing,
        "team" | "staff" | "members" => NavigationDestination::Team,
        "reports" | "analytics" => NavigationDestination::Reports,
        _ => NavigationDestination::Custom(text.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_search_modifiers() {
        let intent = parse_search_modifiers("vacant units");
        assert_eq!(intent.entity_type, Some(EntityType::Unit));
        assert!(intent.filters.iter().any(|f| matches!(f, SearchFilter::Status { value } if value == "vacant")));
    }

    #[test]
    fn test_word_to_entity_type() {
        assert_eq!(word_to_entity_type("units"), Some(EntityType::Unit));
        assert_eq!(word_to_entity_type("residents"), Some(EntityType::Person));
        assert_eq!(word_to_entity_type("xyz"), None);
    }
}
