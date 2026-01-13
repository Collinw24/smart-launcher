//! Query grammar parsing for the launcher.
//!
//! Provides a Nom-based parser that handles:
//! - Plain text search: `"john smith"`
//! - Command mode: `">new-guest-pass"`
//! - Entity reference: `"204"`
//! - Entity + action: `"204 /note Leaking faucet"`
//! - Contextual action: `"/call"`

mod ast;
mod parser;

pub use ast::ParsedQuery;
pub use parser::parse_query;
