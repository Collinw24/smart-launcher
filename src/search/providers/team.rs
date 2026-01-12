//! Team search provider for Users/Team Members.

use async_trait::async_trait;
use sqlx::PgPool;

use crate::error::LauncherError;
use crate::search::models::{EntityType, SearchResult, TeamMemberRow};
use crate::search::provider::SearchProvider;

#[derive(Debug, Default)]
pub struct TeamSearchProvider;

impl TeamSearchProvider {
    pub fn new() -> Self {
        Self
    }

    async fn search_team_members(
        pool: &PgPool,
        property_id: &str,
        query: &str,
        limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        let pattern = format!("{}%", query.to_lowercase());
        let fuzzy_pattern = format!("%{}%", query.to_lowercase());

        let rows = sqlx::query_as::<_, TeamMemberRow>(
            r#"
            SELECT
                u.id,
                u.name,
                u.email,
                u.role::text as role,
                CASE
                    WHEN LOWER(u.name) LIKE $2 THEN 'prefix'
                    WHEN LOWER(u.email) LIKE $2 THEN 'prefix'
                    WHEN LOWER(u.name) LIKE $3 OR LOWER(u.email) LIKE $3 THEN 'contains'
                    ELSE 'fuzzy'
                END as match_type
            FROM users u
            INNER JOIN user_properties up ON up.user_id = u.id
            WHERE up.property_id = $1
              AND u.status = 'active'
              AND (
                LOWER(u.name) LIKE $2
                OR LOWER(u.email) LIKE $2
                OR LOWER(u.name) LIKE $3
                OR LOWER(u.email) LIKE $3
                OR COALESCE(u.name, '') % $4
                OR u.email % $4
              )
            ORDER BY
                CASE WHEN LOWER(COALESCE(u.name, '')) LIKE $2 THEN 0
                     WHEN LOWER(u.email) LIKE $2 THEN 1
                     ELSE 2
                END,
                similarity(COALESCE(u.name, '') || ' ' || u.email, $4) DESC,
                u.name
            LIMIT $5
            "#,
        )
        .bind(property_id)
        .bind(&pattern)
        .bind(&fuzzy_pattern)
        .bind(query)
        .bind(limit)
        .fetch_all(pool)
        .await?;

        Ok(rows.into_iter().map(SearchResult::from).collect())
    }
}

#[async_trait]
impl SearchProvider for TeamSearchProvider {
    fn module_id(&self) -> &'static str {
        "team"
    }

    fn entity_types(&self) -> &[EntityType] {
        &[EntityType::TeamMember]
    }

    async fn search(
        &self,
        pool: &PgPool,
        property_id: &str,
        query: &str,
        limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        Self::search_team_members(pool, property_id, query, limit).await
    }
}
