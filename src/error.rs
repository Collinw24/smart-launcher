//! Error types for the Launcher module.

use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum LauncherError {
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("Invalid query: {0}")]
    InvalidQuery(String),

    #[error("Property not found")]
    PropertyNotFound,

    #[error("Unauthorized")]
    Unauthorized,

    #[error("Forbidden")]
    Forbidden,

    #[error("Internal error: {0}")]
    Internal(String),
}

impl From<crm_core::PropertyAccessError> for LauncherError {
    fn from(err: crm_core::PropertyAccessError) -> Self {
        match err {
            crm_core::PropertyAccessError::Forbidden => LauncherError::Forbidden,
            crm_core::PropertyAccessError::Database(e) => LauncherError::Database(e),
        }
    }
}

impl IntoResponse for LauncherError {
    fn into_response(self) -> Response {
        let (status, message) = match &self {
            LauncherError::Database(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Database error"),
            LauncherError::InvalidQuery(_) => (StatusCode::BAD_REQUEST, "Invalid query"),
            LauncherError::PropertyNotFound => (StatusCode::NOT_FOUND, "Property not found"),
            LauncherError::Unauthorized => (StatusCode::UNAUTHORIZED, "Unauthorized"),
            LauncherError::Forbidden => (StatusCode::FORBIDDEN, "Forbidden"),
            LauncherError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Internal error"),
        };

        let body = serde_json::json!({
            "error": message,
            "details": self.to_string(),
        });

        (status, Json(body)).into_response()
    }
}
