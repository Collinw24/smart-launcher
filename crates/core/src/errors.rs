//! Error types for modules.

use thiserror::Error;

/// Errors that can occur during module lifecycle.
#[derive(Debug, Error)]
pub enum ModuleError {
    #[error("Migration failed: {0}")]
    Migration(String),

    #[error("Initialization failed: {0}")]
    Initialization(String),

    #[error("Shutdown failed: {0}")]
    Shutdown(String),

    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
}

/// Errors that can occur during job execution.
#[derive(Debug, Error)]
pub enum JobError {
    #[error("Job failed: {0}")]
    Failed(String),

    #[error("Job not found: {0}")]
    NotFound(String),

    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("Job skipped: {0}")]
    Skipped(String),
}
