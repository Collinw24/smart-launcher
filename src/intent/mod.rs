//! Intent recognition for the Smart Launcher.
//!
//! This module provides intent detection using FST-based pattern matching.
//! It analyzes user queries to understand their intent (search, create, navigate, etc.)
//! before falling back to raw text search.
//!
//! ## Architecture
//!
//! ```text
//! User Query
//!      │
//!      ▼
//! ┌─────────────────┐
//! │ Intent Matcher  │ ← FST-based O(n) pattern matching
//! │ (this module)   │
//! └────────┬────────┘
//!          │
//!          ▼
//! ┌─────────────────┐
//! │  IntentMatch    │ ← Intent + confidence + remaining query
//! └────────┬────────┘
//!          │
//!    ┌─────┴─────┐
//!    ▼           ▼
//! Search     Navigate/Create/Action
//! Provider   Command Executor
//! ```
//!
//! ## Usage
//!
//! ```rust,ignore
//! use launcher::intent::{detect_intent, Intent};
//!
//! let result = detect_intent("show vacant units");
//! match result.intent {
//!     Intent::Search(s) => {
//!         // s.entity_type = Some(Unit)
//!         // s.filters = [Status("vacant")]
//!     }
//!     Intent::Create(c) => { /* ... */ }
//!     Intent::Navigate(n) => { /* ... */ }
//!     _ => {}
//! }
//! ```
//!
//! ## Supported Patterns
//!
//! | Pattern | Intent | Example |
//! |---------|--------|---------|
//! | `show/find/list {type}` | Search | "show units", "find residents" |
//! | `{type}` alone | Search | "units", "vehicles" |
//! | `vacant/occupied/...` | Search + Filter | "vacant units" |
//! | `new/create {type}` | Create | "new pass", "create lease" |
//! | `revoke/extend/...` | Action | "revoke pass 123" |
//! | `go to/open {dest}` | Navigate | "go to settings" |
//! | `help/?` | Help | "help", "?" |

mod entities;
mod matcher;
mod patterns;
mod types;

pub use entities::{extract_entities, ExtractionResult, ExtractedEntity};
pub use matcher::{detect_intent, suggest_intents, IntentMatcher};
pub use types::{
    ActionIntent, CreateIntent, Intent, IntentMatch, NavigateIntent, NavigationDestination,
    SearchFilter, SearchIntent,
};

/// Analyze a query to detect user intent.
///
/// This is the main entry point for intent detection. It returns an `IntentMatch`
/// containing the detected intent, confidence score, and any remaining query text
/// that wasn't consumed by the intent pattern.
///
/// ## Examples
///
/// ```rust,ignore
/// let m = analyze_query("show vacant units near building A");
/// // m.intent = Search { entity_type: Unit, filters: [vacant] }
/// // m.confidence = 0.95
/// // m.remaining_query = "near building A"
/// ```
pub fn analyze_query(query: &str) -> IntentMatch {
    detect_intent(query)
}

/// Full query analysis with both intent detection and entity extraction.
///
/// Returns intent match enriched with extracted entity hints.
///
/// ## Examples
///
/// ```rust,ignore
/// let result = analyze_query_full("show John in unit 204");
/// // result.intent = Search with entity_hint = Some("204")
/// // result.entities = [Unit("204"), Person("John")]
/// ```
pub fn analyze_query_full(query: &str) -> FullAnalysis {
    use crate::search::EntityType;

    let mut intent_match = detect_intent(query);
    let extraction = extract_entities(query);

    // Enrich search intent with entity hints
    if let Intent::Search(ref mut search) = intent_match.intent {
        // If we found a unit reference and no entity type is set, hint at Unit
        if search.entity_type.is_none() {
            if let Some(unit) = extraction.by_type(EntityType::Unit) {
                if unit.confidence >= 0.8 {
                    search.entity_type = Some(EntityType::Unit);
                    search.entity_hint = Some(unit.reference.clone());
                }
            } else if let Some(person) = extraction.by_type(EntityType::Person) {
                if person.confidence >= 0.8 {
                    search.entity_type = Some(EntityType::Person);
                    search.entity_hint = Some(person.reference.clone());
                }
            }
        } else if search.entity_hint.is_none() {
            // Entity type is set, add hint from extraction if we found one
            if let Some(entity) = extraction.by_type(search.entity_type.unwrap()) {
                search.entity_hint = Some(entity.reference.clone());
            }
        }
    }

    FullAnalysis {
        intent_match,
        extracted_entities: extraction.entities,
    }
}

/// Result of full query analysis (intent + entities).
#[derive(Debug, Clone)]
pub struct FullAnalysis {
    pub intent_match: IntentMatch,
    pub extracted_entities: Vec<ExtractedEntity>,
}

impl FullAnalysis {
    pub fn primary_entity(&self) -> Option<&ExtractedEntity> {
        self.extracted_entities.first()
    }

    pub fn entity_by_type(&self, entity_type: crate::search::EntityType) -> Option<&ExtractedEntity> {
        self.extracted_entities
            .iter()
            .find(|e| e.entity_type == entity_type)
    }
}

/// Check if a query looks like it has explicit intent.
///
/// Returns true if the query starts with a known intent trigger word.
/// Useful for deciding whether to show intent-based UI hints.
pub fn has_explicit_intent(query: &str) -> bool {
    let m = detect_intent(query);
    m.confidence >= 0.7 && !matches!(m.intent, Intent::Unknown)
}
