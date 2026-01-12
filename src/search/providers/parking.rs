//! Parking search provider for Vehicles and Passes.

use async_trait::async_trait;
use sqlx::PgPool;

use crate::error::LauncherError;
use crate::search::models::{EntityType, PassRow, SearchResult, VehicleRow};
use crate::search::provider::SearchProvider;

#[derive(Debug, Default)]
pub struct ParkingSearchProvider;

impl ParkingSearchProvider {
    pub fn new() -> Self {
        Self
    }

    async fn search_vehicles(
        pool: &PgPool,
        property_id: &str,
        query: &str,
        limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        let upper_query = query.to_uppercase();
        let pattern = format!("{}%", upper_query);
        let fuzzy_pattern = format!("%{}%", upper_query);

        let rows = sqlx::query_as::<_, VehicleRow>(
            r#"
            SELECT
                v.id,
                v.plate,
                v.make,
                v.model,
                v.color,
                u.label as unit_label,
                CASE
                    WHEN UPPER(v.plate) ILIKE $2 THEN 'prefix'
                    WHEN UPPER(v.plate) ILIKE $3 THEN 'contains'
                    ELSE 'fuzzy'
                END as match_type
            FROM parking_vehicles v
            LEFT JOIN residents r ON v.resident_id = r.id
            LEFT JOIN units u ON r.unit_id = u.id
            LEFT JOIN properties prop ON u.property_id = prop.id
            WHERE prop.id = $1
              AND v.status = 'active'
              AND (
                UPPER(v.plate) ILIKE $2
                OR UPPER(v.plate) ILIKE $3
                OR v.plate % $4
              )
            ORDER BY
                CASE WHEN UPPER(v.plate) ILIKE $2 THEN 0
                     WHEN UPPER(v.plate) ILIKE $3 THEN 1
                     ELSE 2
                END,
                similarity(v.plate, $4) DESC,
                v.plate
            LIMIT $5
            "#,
        )
        .bind(property_id)
        .bind(&pattern)
        .bind(&fuzzy_pattern)
        .bind(&upper_query)
        .bind(limit)
        .fetch_all(pool)
        .await?;

        Ok(rows.into_iter().map(SearchResult::from).collect())
    }

    async fn search_passes(
        pool: &PgPool,
        property_id: &str,
        query: &str,
        limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        let pattern = format!("{}%", query);
        let fuzzy_pattern = format!("%{}%", query);

        let rows = sqlx::query_as::<_, PassRow>(
            r#"
            SELECT
                pp.id,
                pp.pass_code,
                pp.category::text,
                pp.status::text,
                u.label as unit_label,
                CASE
                    WHEN pp.pass_code ILIKE $2 THEN 'prefix'
                    WHEN pp.pass_code ILIKE $3 THEN 'contains'
                    ELSE 'fuzzy'
                END as match_type
            FROM parking_passes pp
            LEFT JOIN units u ON pp.unit_id = u.id
            WHERE pp.property_id = $1
              AND pp.status IN ('active', 'pending_activation')
              AND (
                pp.pass_code ILIKE $2
                OR pp.pass_code ILIKE $3
                OR pp.pass_code % $4
              )
            ORDER BY
                CASE WHEN pp.pass_code ILIKE $2 THEN 0
                     WHEN pp.pass_code ILIKE $3 THEN 1
                     ELSE 2
                END,
                similarity(pp.pass_code, $4) DESC,
                pp.pass_code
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
impl SearchProvider for ParkingSearchProvider {
    fn module_id(&self) -> &'static str {
        "parking"
    }

    fn entity_types(&self) -> &[EntityType] {
        &[EntityType::Vehicle, EntityType::Pass, EntityType::GuestPass]
    }

    async fn search(
        &self,
        pool: &PgPool,
        property_id: &str,
        query: &str,
        limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        let (vehicles, passes) = tokio::join!(
            Self::search_vehicles(pool, property_id, query, limit),
            Self::search_passes(pool, property_id, query, limit),
        );

        let mut results = Vec::new();
        results.extend(vehicles?);
        results.extend(passes?);

        Ok(results)
    }
}
