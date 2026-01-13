//! Leasing search provider for Leases.

use async_trait::async_trait;
use sqlx::PgPool;

use crate::error::LauncherError;
use crate::search::models::{EntityType, LeaseRow, SearchResult};
use crate::search::provider::SearchProvider;

#[derive(Debug, Default)]
pub struct LeasingSearchProvider;

impl LeasingSearchProvider {
    pub fn new() -> Self {
        Self
    }

    async fn search_leases(
        pool: &PgPool,
        property_id: &str,
        query: &str,
        limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        let pattern = format!("%{}%", query);
        let query_lower = query.to_lowercase();

        let rows = sqlx::query_as::<_, LeaseRow>(
            r#"
            SELECT
                l.id,
                u.label as unit_label,
                l.status::text,
                l.lease_start,
                l.lease_end,
                (
                    SELECT CONCAT(p.first_name, ' ', p.last_name)
                    FROM lease_occupants lo
                    JOIN persons p ON lo.person_id = p.id
                    WHERE lo.lease_id = l.id AND lo.occupant_type = 'primary'
                    LIMIT 1
                ) as primary_resident,
                CASE
                    WHEN u.label ILIKE $2 THEN 'prefix'
                    WHEN l.status::text ILIKE $2 THEN 'exact'
                    ELSE 'contains'
                END as match_type
            FROM leases l
            JOIN units u ON l.unit_id = u.id
            WHERE l.property_id = $1
              AND l.status != 'voided'
              AND (
                u.label ILIKE $2
                OR l.status::text ILIKE $3
                OR EXISTS (
                    SELECT 1 FROM lease_occupants lo
                    JOIN persons p ON lo.person_id = p.id
                    WHERE lo.lease_id = l.id
                      AND CONCAT(p.first_name, ' ', p.last_name) ILIKE $2
                )
              )
            ORDER BY
                CASE WHEN u.label ILIKE $2 THEN 0
                     WHEN l.status::text ILIKE $3 THEN 1
                     ELSE 2
                END,
                l.created_at DESC
            LIMIT $4
            "#,
        )
        .bind(property_id)
        .bind(&pattern)
        .bind(&query_lower)
        .bind(limit)
        .fetch_all(pool)
        .await?;

        Ok(rows.into_iter().map(SearchResult::from).collect())
    }
}

#[async_trait]
impl SearchProvider for LeasingSearchProvider {
    fn module_id(&self) -> &'static str {
        "leasing"
    }

    fn entity_types(&self) -> &[EntityType] {
        &[EntityType::Lease]
    }

    async fn search(
        &self,
        pool: &PgPool,
        property_id: &str,
        query: &str,
        limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        Self::search_leases(pool, property_id, query, limit).await
    }
}
