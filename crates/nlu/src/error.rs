//! NLU error types.

use thiserror::Error;

/// Result type for NLU operations.
pub type NluResult<T> = Result<T, NluError>;

/// Errors that can occur during NLU operations.
#[derive(Error, Debug)]
pub enum NluError {
    #[error("Parse error: {0}")]
    ParseError(String),

    #[error("LLM provider error: {0}")]
    ProviderError(String),

    #[error("Action not found: {0}")]
    ActionNotFound(String),

    #[error("Invalid parameters: {0}")]
    InvalidParams(String),

    #[error("Execution error: {0}")]
    ExecutionError(String),

    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("Database error: {0}")]
    DatabaseError(#[from] sqlx::Error),

    #[error("HTTP error: {0}")]
    HttpError(#[from] reqwest::Error),

    #[error("JSON error: {0}")]
    JsonError(#[from] serde_json::Error),

    #[error("SQL validation error: {0}")]
    SqlValidationError(String),

    #[error("Timeout: {0}")]
    Timeout(String),

    #[error("Rate limited")]
    RateLimited,

    #[error("Context too large: {0}")]
    ContextTooLarge(String),
}

impl NluError {
    /// Check if this error is retryable.
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            NluError::ProviderError(_) | NluError::Timeout(_) | NluError::RateLimited
        )
    }
}
