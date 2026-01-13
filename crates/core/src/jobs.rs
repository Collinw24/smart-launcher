//! Background job definitions.
//!
//! Modules define scheduled and event-triggered jobs.
//!
//! Note: Definition types with `&'static str` fields only derive Serialize.

use serde::{Deserialize, Serialize};

/// What triggers a job to run.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum JobTrigger {
    /// Cron-based schedule (e.g., "*/5 * * * *" for every 5 minutes)
    Scheduled { cron: &'static str },
    /// Triggered by a domain event
    Event { event: &'static str },
    /// Manual trigger only
    Manual,
}

/// Definition of a background job.
#[derive(Debug, Clone, Serialize)]
pub struct JobDefinition {
    /// Unique job ID (e.g., "parking.expire-guest-passes")
    pub id: &'static str,
    /// Human-readable description
    pub description: &'static str,
    /// What triggers this job
    pub trigger: JobTrigger,
}

/// Result of running a job (uses owned strings for serialization round-trips).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobResult {
    /// Whether the job succeeded
    pub success: bool,
    /// Number of items processed
    pub items_processed: usize,
    /// Optional message
    pub message: Option<String>,
    /// Duration in milliseconds
    pub duration_ms: u64,
}

impl JobResult {
    /// Create a successful job result.
    pub fn success(items_processed: usize, duration_ms: u64) -> Self {
        Self {
            success: true,
            items_processed,
            message: None,
            duration_ms,
        }
    }

    /// Create a successful job result with a message.
    pub fn success_with_message(items_processed: usize, message: String, duration_ms: u64) -> Self {
        Self {
            success: true,
            items_processed,
            message: Some(message),
            duration_ms,
        }
    }

    /// Create a failed job result.
    pub fn failure(message: String, duration_ms: u64) -> Self {
        Self {
            success: false,
            items_processed: 0,
            message: Some(message),
            duration_ms,
        }
    }
}
