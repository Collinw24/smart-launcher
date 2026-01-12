//! Core search provider for Units, Persons, and Settings.

use async_trait::async_trait;
use sqlx::PgPool;

use crate::error::LauncherError;
use crate::search::models::{EntityType, PersonRow, SearchResult, UnitRow};
use crate::search::provider::SearchProvider;
use crate::settings::search_settings;

#[derive(Debug, Default)]
pub struct CoreSearchProvider;

impl CoreSearchProvider {
    pub fn new() -> Self {
        Self
    }

    async fn search_units(
        pool: &PgPool,
        property_id: &str,
        query: &str,
        limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        let pattern = format!("{}%", query);
        let fuzzy_pattern = format!("%{}%", query);

        let rows = sqlx::query_as::<_, UnitRow>(
            r#"
            SELECT
                u.id,
                u.label,
                p.name as property_name,
                (SELECT COUNT(*) FROM residents r WHERE r.unit_id = u.id AND r.status = 'current') as resident_count,
                CASE
                    WHEN u.label ILIKE $2 THEN 'prefix'
                    WHEN u.label ILIKE $3 THEN 'contains'
                    ELSE 'fuzzy'
                END as match_type
            FROM units u
            JOIN properties p ON u.property_id = p.id
            WHERE u.property_id = $1
              AND u.status = 'active'
              AND (
                u.label ILIKE $2
                OR u.label ILIKE $3
                OR u.label % $4
              )
            ORDER BY
                CASE WHEN u.label ILIKE $2 THEN 0
                     WHEN u.label ILIKE $3 THEN 1
                     ELSE 2
                END,
                similarity(u.label, $4) DESC,
                u.label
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

    async fn search_persons(
        pool: &PgPool,
        property_id: &str,
        query: &str,
        limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        let pattern = format!("{}%", query);
        let fuzzy_pattern = format!("%{}%", query);

        let rows = sqlx::query_as::<_, PersonRow>(
            r#"
            SELECT
                p.id,
                p.first_name,
                p.last_name,
                CONCAT(p.first_name, ' ', p.last_name) as full_name,
                p.email,
                p.person_type,
                u.label as unit_label,
                CASE
                    WHEN p.first_name ILIKE $2 OR p.last_name ILIKE $2 THEN 'prefix'
                    WHEN CONCAT(p.first_name, ' ', p.last_name) ILIKE $3 THEN 'contains'
                    ELSE 'fuzzy'
                END as match_type
            FROM persons p
            LEFT JOIN residents r ON r.person_id = p.id AND r.status = 'current'
            LEFT JOIN units u ON r.unit_id = u.id
            WHERE p.property_id = $1
              AND (
                p.first_name ILIKE $2
                OR p.last_name ILIKE $2
                OR p.email ILIKE $3
                OR CONCAT(p.first_name, ' ', p.last_name) ILIKE $3
                OR CONCAT(p.first_name, ' ', p.last_name) % $4
              )
            ORDER BY
                CASE WHEN p.first_name ILIKE $2 THEN 0
                     WHEN p.last_name ILIKE $2 THEN 1
                     ELSE 2
                END,
                similarity(CONCAT(p.first_name, ' ', p.last_name), $4) DESC,
                p.last_name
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
impl SearchProvider for CoreSearchProvider {
    fn module_id(&self) -> &'static str {
        "core"
    }

    fn entity_types(&self) -> &[EntityType] {
        &[EntityType::Unit, EntityType::Person, EntityType::Setting]
    }

    async fn search(
        &self,
        pool: &PgPool,
        property_id: &str,
        query: &str,
        limit: i32,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        let (units, persons) = tokio::join!(
            Self::search_units(pool, property_id, query, limit),
            Self::search_persons(pool, property_id, query, limit),
        );

        let settings = search_settings(query, limit as usize);

        let mut results = Vec::new();
        results.extend(units?);
        results.extend(persons?);
        results.extend(settings);

        Ok(results)
    }
}
