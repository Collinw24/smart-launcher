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

    #[error("Internal error: {0}")]
    Internal(String),
}

impl IntoResponse for LauncherError {
    fn into_response(self) -> Response {
        let (status, message) = match &self {
            LauncherError::Database(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Database error"),
            LauncherError::InvalidQuery(_) => (StatusCode::BAD_REQUEST, "Invalid query"),
            LauncherError::PropertyNotFound => (StatusCode::NOT_FOUND, "Property not found"),
            LauncherError::Unauthorized => (StatusCode::UNAUTHORIZED, "Unauthorized"),
            LauncherError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "Internal error"),
        };

        let body = serde_json::json!({
            "error": message,
            "details": self.to_string(),
        });

        (status, Json(body)).into_response()
    }
}
