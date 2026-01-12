//! Abstract Syntax Tree for launcher query grammar.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ParsedQuery {
    /// Plain text search: "john smith"
    Search { text: String },

    /// Command mode: ">new-guest-pass"
    Command { name: String },

    /// Entity reference only: "204"
    Entity { identifier: String },

    /// Entity with action: "204 /note Leaking faucet"
    EntityAction {
        entity: String,
        action: String,
        payload: Option<String>,
    },

    /// Contextual action (no entity): "/call"
    ContextualAction {
        action: String,
        payload: Option<String>,
    },
}

impl ParsedQuery {
    pub fn is_command_mode(&self) -> bool {
        matches!(self, ParsedQuery::Command { .. })
    }

    pub fn is_action(&self) -> bool {
        matches!(
            self,
            ParsedQuery::EntityAction { .. } | ParsedQuery::ContextualAction { .. }
        )
    }

    pub fn search_term(&self) -> Option<&str> {
        match self {
            ParsedQuery::Search { text } => Some(text),
            ParsedQuery::Entity { identifier } => Some(identifier),
            ParsedQuery::EntityAction { entity, .. } => Some(entity),
            _ => None,
        }
    }
}
