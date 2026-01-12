//! Database queries for entity search.
//!
//! Each entity type has its own search function that runs in parallel.
//! Uses pg_trgm for fuzzy matching.

use sqlx::PgPool;
use uuid::Uuid;

use super::models::{PassRow, PersonRow, SearchResult, UnitRow, VehicleRow};

/// Search units by label.
pub async fn search_units(
    pool: &PgPool,
    property_id: Uuid,
    query: &str,
    limit: i32,
) -> Result<Vec<SearchResult>, sqlx::Error> {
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

/// Search persons by name or email.
pub async fn search_persons(
    pool: &PgPool,
    property_id: Uuid,
    query: &str,
    limit: i32,
) -> Result<Vec<SearchResult>, sqlx::Error> {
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

/// Search vehicles by plate.
pub async fn search_vehicles(
    pool: &PgPool,
    property_id: Uuid,
    query: &str,
    limit: i32,
) -> Result<Vec<SearchResult>, sqlx::Error> {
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

/// Search passes by pass code.
pub async fn search_passes(
    pool: &PgPool,
    property_id: Uuid,
    query: &str,
    limit: i32,
) -> Result<Vec<SearchResult>, sqlx::Error> {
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

/// Search all entity types in parallel.
pub async fn search_all(
    pool: &PgPool,
    property_id: Uuid,
    query: &str,
    limit: i32,
) -> Vec<SearchResult> {
    let (units, persons, vehicles, passes) = tokio::join!(
        search_units(pool, property_id, query, limit),
        search_persons(pool, property_id, query, limit),
        search_vehicles(pool, property_id, query, limit),
        search_passes(pool, property_id, query, limit),
    );

    let mut results = Vec::new();
    results.extend(units.unwrap_or_default());
    results.extend(persons.unwrap_or_default());
    results.extend(vehicles.unwrap_or_default());
    results.extend(passes.unwrap_or_default());

    results
}
