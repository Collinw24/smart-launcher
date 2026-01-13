//! Common authentication types shared across modules.

use serde::{Deserialize, Serialize};
use sqlx::PgPool;

/// The authenticated user context available to module handlers.
///
/// This type is provided by the core auth middleware and can be extracted
/// via `Extension<CurrentUser>` in any module handler.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurrentUser {
    /// User ID (UUID as string)
    pub id: String,
    /// User email
    pub email: String,
    /// User's role
    pub role: String,
    /// Organization ID (if applicable)
    pub org_id: Option<String>,
}

impl CurrentUser {
    /// Create a new CurrentUser instance.
    pub fn new(id: impl Into<String>, email: impl Into<String>, role: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            email: email.into(),
            role: role.into(),
            org_id: None,
        }
    }

    /// Set the organization ID.
    pub fn with_org(mut self, org_id: impl Into<String>) -> Self {
        self.org_id = Some(org_id.into());
        self
    }

    /// Check if user has super_admin or org_admin role (bypasses property checks).
    pub fn is_admin(&self) -> bool {
        matches!(self.role.as_str(), "super_admin" | "org_admin")
    }
}

/// Check if a user has access to a specific property.
///
/// Returns true if:
/// - User has super_admin or org_admin role (full access)
/// - User has an entry in user_properties for this property
pub async fn check_property_access(
    pool: &PgPool,
    user: &CurrentUser,
    property_id: &str,
) -> Result<bool, sqlx::Error> {
    if user.is_admin() {
        return Ok(true);
    }

    let has_access: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM user_properties WHERE user_id = $1 AND property_id = $2)",
    )
    .bind(&user.id)
    .bind(property_id)
    .fetch_one(pool)
    .await?;

    Ok(has_access)
}

/// Verify user has access to property, returning an error if not.
///
/// Use this in handlers to enforce property-level authorization:
/// ```ignore
/// require_property_access(&pool, &user, &property_id).await?;
/// ```
pub async fn require_property_access(
    pool: &PgPool,
    user: &CurrentUser,
    property_id: &str,
) -> Result<(), PropertyAccessError> {
    if check_property_access(pool, user, property_id).await? {
        Ok(())
    } else {
        Err(PropertyAccessError::Forbidden)
    }
}

/// Error type for property access checks.
#[derive(Debug, thiserror::Error)]
pub enum PropertyAccessError {
    #[error("Access denied to this property")]
    Forbidden,
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),
}
