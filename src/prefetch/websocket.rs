//! WebSocket handler for ghost prefetching.
//!
//! Provides a bidirectional channel between the launcher frontend and backend.
//! When a user selects an entity, the backend pushes related entities to
//! the frontend cache for instant access on subsequent searches.

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        State,
    },
    response::IntoResponse,
};
use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;

use crate::search::{EntityType, SearchResult};
use super::relationships::get_related_entities;

/// Messages sent from client to server.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    /// Entity was accessed, request prefetch
    EntityAccessed {
        entity_type: String,
        entity_id: String,
        property_id: String,
    },
    /// Heartbeat to keep connection alive
    Ping,
}

/// Messages sent from server to client.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PrefetchMessage {
    /// Prefetched entities ready for cache
    PrefetchResults {
        source_entity: String,
        results: Vec<SearchResult>,
    },
    /// Acknowledge connection
    Connected {
        session_id: String,
    },
    /// Heartbeat response
    Pong,
}

/// WebSocket upgrade handler for prefetch connections.
pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(pool): State<PgPool>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_socket(socket, pool))
}

async fn handle_socket(socket: WebSocket, pool: PgPool) {
    let (mut sender, mut receiver) = socket.split();

    // Generate session ID
    let session_id = uuid::Uuid::new_v4().to_string();

    // Send connection acknowledgment
    let connected = PrefetchMessage::Connected {
        session_id: session_id.clone(),
    };
    if let Ok(json) = serde_json::to_string(&connected) {
        let _ = sender.send(Message::Text(json.into())).await;
    }

    tracing::debug!(session_id = %session_id, "Prefetch WebSocket connected");

    // Process incoming messages
    while let Some(msg) = receiver.next().await {
        let msg = match msg {
            Ok(m) => m,
            Err(e) => {
                tracing::debug!(error = ?e, "WebSocket receive error");
                break;
            }
        };

        match msg {
            Message::Text(text) => {
                if let Ok(parsed) = serde_json::from_str::<ClientMessage>(&text) {
                    match parsed {
                        ClientMessage::EntityAccessed {
                            entity_type,
                            entity_id,
                            property_id,
                        } => {
                            let entity_type_enum = match entity_type.as_str() {
                                "unit" => EntityType::Unit,
                                "person" => EntityType::Person,
                                "vehicle" => EntityType::Vehicle,
                                "pass" => EntityType::Pass,
                                "guest_pass" => EntityType::GuestPass,
                                _ => continue,
                            };

                            // Fetch related entities
                            let related = get_related_entities(
                                &pool,
                                &property_id,
                                entity_type_enum,
                                &entity_id,
                            )
                            .await;

                            if !related.is_empty() {
                                let response = PrefetchMessage::PrefetchResults {
                                    source_entity: format!("{}:{}", entity_type, entity_id),
                                    results: related,
                                };

                                if let Ok(json) = serde_json::to_string(&response) {
                                    if sender.send(Message::Text(json.into())).await.is_err() {
                                        break;
                                    }
                                }
                            }
                        }

                        ClientMessage::Ping => {
                            let pong = PrefetchMessage::Pong;
                            if let Ok(json) = serde_json::to_string(&pong) {
                                if sender.send(Message::Text(json.into())).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                }
            }

            Message::Close(_) => {
                tracing::debug!(session_id = %session_id, "WebSocket closed by client");
                break;
            }

            Message::Ping(data) => {
                let _ = sender.send(Message::Pong(data)).await;
            }

            _ => {}
        }
    }

    tracing::debug!(session_id = %session_id, "Prefetch WebSocket disconnected");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_message_deserialization() {
        let json = r#"{"type":"entity_accessed","entity_type":"unit","entity_id":"123","property_id":"prop1"}"#;
        let parsed: ClientMessage = serde_json::from_str(json).unwrap();

        match parsed {
            ClientMessage::EntityAccessed { entity_type, entity_id, .. } => {
                assert_eq!(entity_type, "unit");
                assert_eq!(entity_id, "123");
            }
            _ => panic!("Wrong message type"),
        }
    }

    #[test]
    fn test_ping_deserialization() {
        let json = r#"{"type":"ping"}"#;
        let parsed: ClientMessage = serde_json::from_str(json).unwrap();
        assert!(matches!(parsed, ClientMessage::Ping));
    }

    #[test]
    fn test_pong_serialization() {
        let pong = PrefetchMessage::Pong;
        let json = serde_json::to_string(&pong).unwrap();
        assert!(json.contains("pong"));
    }

    #[test]
    fn test_prefetch_results_serialization() {
        let msg = PrefetchMessage::PrefetchResults {
            source_entity: "unit:123".to_string(),
            results: vec![],
        };

        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains("prefetch_results"));
        assert!(json.contains("source_entity"));
    }

    #[test]
    fn test_connected_serialization() {
        let msg = PrefetchMessage::Connected {
            session_id: "test-session".to_string(),
        };

        let json = serde_json::to_string(&msg).unwrap();
        assert!(json.contains("connected"));
        assert!(json.contains("test-session"));
    }
}
