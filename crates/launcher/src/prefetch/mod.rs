//! Ghost prefetching for launcher results.
//!
//! When a user selects an entity, we proactively fetch related entities
//! and push them to the client cache via WebSocket. This enables instant
//! results when the user re-opens the launcher.

mod relationships;
mod websocket;

pub use relationships::get_related_entities;
pub use websocket::{ws_handler, PrefetchMessage};
