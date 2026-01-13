//! Event bus for cross-module communication.
//!
//! The EventBus provides a decoupled way for modules to communicate via events.
//! Events are persisted first (for audit trail), then dispatched to handlers.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use sqlx::PgPool;
use thiserror::Error;
use tokio::sync::RwLock;
use tracing::{error, info, warn};

use crate::events::DomainEvent;

/// Error types for the event bus.
#[derive(Debug, Error)]
pub enum EventBusError {
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("Handler error: {0}")]
    Handler(String),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

/// Type alias for async event handler functions.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Type alias for event handler closures.
pub type EventHandlerFn = Arc<
    dyn Fn(DomainEvent, PgPool) -> BoxFuture<'static, Result<(), EventBusError>> + Send + Sync,
>;

/// Definition of an event handler for the Module trait.
#[derive(Debug, Clone)]
pub struct EventHandlerDefinition {
    /// The event key to listen for (e.g., "leasing.lease.executed")
    pub event_key: &'static str,
    /// Unique handler ID within the module
    pub handler_id: &'static str,
    /// Human-readable description
    pub description: &'static str,
}

/// An event subscription with its handler.
pub struct EventSubscription {
    pub module_id: &'static str,
    pub handler_id: &'static str,
    pub handler: EventHandlerFn,
}

/// The event bus manages event emission, persistence, and dispatch.
pub struct EventBus {
    handlers: RwLock<HashMap<String, Vec<EventSubscription>>>,
    pool: PgPool,
}

impl EventBus {
    /// Create a new event bus.
    pub fn new(pool: PgPool) -> Self {
        Self {
            handlers: RwLock::new(HashMap::new()),
            pool,
        }
    }

    /// Subscribe a handler to an event.
    pub async fn subscribe(
        &self,
        event_key: &str,
        module_id: &'static str,
        handler_id: &'static str,
        handler: EventHandlerFn,
    ) {
        let mut handlers = self.handlers.write().await;
        let subscriptions = handlers.entry(event_key.to_string()).or_default();

        subscriptions.push(EventSubscription {
            module_id,
            handler_id,
            handler,
        });

        info!(
            event_key = event_key,
            module = module_id,
            handler = handler_id,
            "Registered event handler"
        );
    }

    /// Emit an event. Persists first, then dispatches to handlers.
    ///
    /// Returns the persisted event ID.
    pub async fn emit(&self, event: DomainEvent) -> Result<String, EventBusError> {
        let event_id = self.persist_event(&event).await?;

        info!(
            event_id = %event_id,
            event_key = %event.key,
            property_id = %event.property_id,
            "Event persisted"
        );

        if let Err(e) = self.dispatch(&event, &event_id).await {
            warn!(
                event_id = %event_id,
                event_key = %event.key,
                error = %e,
                "Error dispatching event (event still persisted)"
            );
        }

        Ok(event_id)
    }

    /// Persist an event to the database.
    async fn persist_event(&self, event: &DomainEvent) -> Result<String, EventBusError> {
        let id = cuid2::create_id();

        sqlx::query(
            r#"
            INSERT INTO domain_events (id, key, property_id, user_id, payload, status, created_at)
            VALUES ($1, $2, $3, $4, $5, 'pending', NOW())
            "#,
        )
        .bind(&id)
        .bind(&event.key)
        .bind(event.property_id.to_string())
        .bind(event.user_id.map(|u| u.to_string()))
        .bind(&event.payload)
        .execute(&self.pool)
        .await?;

        Ok(id)
    }

    /// Dispatch an event to all registered handlers.
    async fn dispatch(&self, event: &DomainEvent, event_id: &str) -> Result<(), EventBusError> {
        let handlers = self.handlers.read().await;
        let subscriptions = match handlers.get(&event.key) {
            Some(subs) => subs,
            None => {
                self.mark_event_processed(event_id).await?;
                return Ok(());
            }
        };

        let mut all_succeeded = true;
        let mut errors = Vec::new();

        for sub in subscriptions {
            info!(
                event_id = %event_id,
                event_key = %event.key,
                module = sub.module_id,
                handler = sub.handler_id,
                "Dispatching to handler"
            );

            match (sub.handler)(event.clone(), self.pool.clone()).await {
                Ok(()) => {
                    info!(
                        event_id = %event_id,
                        module = sub.module_id,
                        handler = sub.handler_id,
                        "Handler completed successfully"
                    );
                }
                Err(e) => {
                    error!(
                        event_id = %event_id,
                        module = sub.module_id,
                        handler = sub.handler_id,
                        error = %e,
                        "Handler failed"
                    );
                    all_succeeded = false;
                    errors.push(format!("{}:{}: {}", sub.module_id, sub.handler_id, e));
                }
            }
        }

        if all_succeeded {
            self.mark_event_processed(event_id).await?;
        } else {
            self.mark_event_failed(event_id, &errors.join("; ")).await?;
        }

        Ok(())
    }

    /// Mark an event as processed.
    async fn mark_event_processed(&self, event_id: &str) -> Result<(), EventBusError> {
        sqlx::query(
            r#"
            UPDATE domain_events
            SET status = 'processed', processed_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(event_id)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Mark an event as failed.
    async fn mark_event_failed(&self, event_id: &str, error: &str) -> Result<(), EventBusError> {
        sqlx::query(
            r#"
            UPDATE domain_events
            SET status = 'failed', error = $2, processed_at = NOW()
            WHERE id = $1
            "#,
        )
        .bind(event_id)
        .bind(error)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// Process any pending events (for background job recovery).
    pub async fn process_pending_events(&self) -> Result<usize, EventBusError> {
        #[derive(sqlx::FromRow)]
        struct PendingEvent {
            id: String,
            key: String,
            property_id: String,
            user_id: Option<String>,
            payload: serde_json::Value,
            created_at: chrono::DateTime<chrono::Utc>,
        }

        let pending: Vec<PendingEvent> = sqlx::query_as(
            r#"
            SELECT id, key, property_id, user_id, payload, created_at
            FROM domain_events
            WHERE status = 'pending'
            ORDER BY created_at ASC
            LIMIT 100
            FOR UPDATE SKIP LOCKED
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        let count = pending.len();
        if count > 0 {
            info!(count = count, "Processing pending events");
        }

        for row in pending {
            let property_id = match row.property_id.parse() {
                Ok(id) => id,
                Err(_) => {
                    error!(
                        event_id = %row.id,
                        property_id = %row.property_id,
                        "Skipping event with invalid property_id UUID"
                    );
                    continue;
                }
            };

            let event = DomainEvent {
                key: row.key,
                payload: row.payload,
                property_id,
                user_id: row.user_id.and_then(|s| s.parse().ok()),
                timestamp: row.created_at,
            };

            if let Err(e) = self.dispatch(&event, &row.id).await {
                error!(event_id = %row.id, error = %e, "Failed to process pending event");
            }
        }

        Ok(count)
    }

    /// Get the database pool (for handlers that need it).
    pub fn pool(&self) -> &PgPool {
        &self.pool
    }
}
