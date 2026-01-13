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
        let (status, message, details) = match self {
            LauncherError::Database(ref err) => {
                tracing::error!("Launcher database error: {:?}", err);
                (StatusCode::INTERNAL_SERVER_ERROR, "Database error", None)
            }
            LauncherError::InvalidQuery(ref msg) => {
                (StatusCode::BAD_REQUEST, "Invalid query", Some(msg.clone()))
            }
            LauncherError::PropertyNotFound => {
                (StatusCode::NOT_FOUND, "Property not found", None)
            }
            LauncherError::Unauthorized => {
                (StatusCode::UNAUTHORIZED, "Unauthorized", None)
            }
            LauncherError::Forbidden => {
                (StatusCode::FORBIDDEN, "Forbidden", None)
            }
            LauncherError::Internal(ref err) => {
                tracing::error!("Launcher internal error: {}", err);
                (StatusCode::INTERNAL_SERVER_ERROR, "Internal error", None)
            }
        };

        let body = if let Some(d) = details {
            serde_json::json!({ "error": message, "details": d })
        } else {
            serde_json::json!({ "error": message })
        };

        (status, Json(body)).into_response()
    }
}
