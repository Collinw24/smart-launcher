//! Tantivy-powered search integration.
//!
//! Provides fast full-text search using Tantivy indices, complementing
//! the SQL-based search providers for improved latency.
//!
//! ## Lazy Indexing
//!
//! The index is built lazily on first search for a property. This avoids
//! blocking startup and spreads the indexing cost across requests.

use search::{Document, SearchEngine, SearchHit, SearchableUnit};
use sqlx::PgPool;
use std::collections::HashSet;
use std::sync::{Arc, RwLock};
use tracing::info;

use super::models::{EntityType, SearchResult};
use crate::error::LauncherError;

/// Service for Tantivy-powered search.
///
/// Manages search indices per property and provides fast full-text search.
/// Indices are built lazily on first search for each property.
pub struct TantivyService {
    engine: Arc<SearchEngine>,
    indexed_properties: RwLock<HashSet<String>>,
}

impl TantivyService {
    /// Create a new in-memory Tantivy service.
    pub fn new() -> Self {
        Self {
            engine: Arc::new(SearchEngine::in_memory()),
            indexed_properties: RwLock::new(HashSet::new()),
        }
    }

    /// Get the underlying search engine.
    pub fn engine(&self) -> &SearchEngine {
        &self.engine
    }

    /// Check if a property has been indexed.
    pub fn is_indexed(&self, property_id: &str) -> bool {
        self.indexed_properties
            .read()
            .map(|set| set.contains(property_id))
            .unwrap_or(false)
    }

    /// Ensure a property is indexed, indexing lazily if needed.
    pub async fn ensure_indexed(&self, pool: &PgPool, property_id: &str) -> Result<(), LauncherError> {
        if self.is_indexed(property_id) {
            return Ok(());
        }

        self.index_property(pool, property_id).await?;
        Ok(())
    }

    /// Search with automatic lazy indexing.
    pub async fn search_with_indexing(
        &self,
        pool: &PgPool,
        property_id: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        self.ensure_indexed(pool, property_id).await?;
        self.search(property_id, query, limit)
    }

    /// Search with entity type filter and automatic lazy indexing.
    pub async fn search_typed_with_indexing(
        &self,
        pool: &PgPool,
        property_id: &str,
        query: &str,
        entity_type: EntityType,
        limit: usize,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        self.ensure_indexed(pool, property_id).await?;
        self.search_typed(property_id, query, entity_type, limit)
    }

    /// Search the Tantivy index for a property (without auto-indexing).
    pub fn search(
        &self,
        property_id: &str,
        query: &str,
        limit: usize,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        let hits = self
            .engine
            .search(property_id, query, Some(limit))
            .map_err(|e| LauncherError::Internal(format!("Tantivy search error: {}", e)))?;

        Ok(hits.into_iter().map(SearchResult::from).collect())
    }

    /// Search with entity type filter (without auto-indexing).
    pub fn search_typed(
        &self,
        property_id: &str,
        query: &str,
        entity_type: EntityType,
        limit: usize,
    ) -> Result<Vec<SearchResult>, LauncherError> {
        let type_str = entity_type_to_str(entity_type);
        let hits = self
            .engine
            .search_typed(property_id, query, type_str, Some(limit))
            .map_err(|e| LauncherError::Internal(format!("Tantivy search error: {}", e)))?;

        Ok(hits.into_iter().map(SearchResult::from).collect())
    }

    /// Index all entities for a property from the database.
    ///
    /// This is called automatically on first search (lazy indexing) or
    /// manually via the /reindex endpoint.
    pub async fn index_property(&self, pool: &PgPool, property_id: &str) -> Result<usize, LauncherError> {
        let start = std::time::Instant::now();
        let mut total = 0;

        // Clear existing index for this property
        let _ = self.engine.clear_index(property_id);

        // Index units
        let units = self.fetch_units(pool, property_id).await?;
        total += units.len();
        if !units.is_empty() {
            self.engine
                .index_documents(property_id, units)
                .map_err(|e| LauncherError::Internal(format!("Index error: {}", e)))?;
        }

        // Index persons
        let persons = self.fetch_persons(pool, property_id).await?;
        total += persons.len();
        if !persons.is_empty() {
            self.engine
                .index_documents(property_id, persons)
                .map_err(|e| LauncherError::Internal(format!("Index error: {}", e)))?;
        }

        // Index vehicles
        let vehicles = self.fetch_vehicles(pool, property_id).await?;
        total += vehicles.len();
        if !vehicles.is_empty() {
            self.engine
                .index_documents(property_id, vehicles)
                .map_err(|e| LauncherError::Internal(format!("Index error: {}", e)))?;
        }

        // Index passes
        let passes = self.fetch_passes(pool, property_id).await?;
        total += passes.len();
        if !passes.is_empty() {
            self.engine
                .index_documents(property_id, passes)
                .map_err(|e| LauncherError::Internal(format!("Index error: {}", e)))?;
        }

        // Index prospects
        let prospects = self.fetch_prospects(pool, property_id).await?;
        total += prospects.len();
        if !prospects.is_empty() {
            self.engine
                .index_documents(property_id, prospects)
                .map_err(|e| LauncherError::Internal(format!("Index error: {}", e)))?;
        }

        // Index leases
        let leases = self.fetch_leases(pool, property_id).await?;
        total += leases.len();
        if !leases.is_empty() {
            self.engine
                .index_documents(property_id, leases)
                .map_err(|e| LauncherError::Internal(format!("Index error: {}", e)))?;
        }

        // Mark property as indexed
        if let Ok(mut set) = self.indexed_properties.write() {
            set.insert(property_id.to_string());
        }

        let elapsed = start.elapsed();
        info!(
            property_id,
            total,
            elapsed_ms = elapsed.as_millis(),
            "Indexed property entities"
        );
        Ok(total)
    }

    /// Force reindex a property (clears and rebuilds).
    pub async fn reindex_property(&self, pool: &PgPool, property_id: &str) -> Result<usize, LauncherError> {
        // Remove from indexed set to force rebuild
        if let Ok(mut set) = self.indexed_properties.write() {
            set.remove(property_id);
        }
        self.index_property(pool, property_id).await
    }

    /// Index a single entity.
    pub fn index_entity(&self, property_id: &str, document: Document) -> Result<(), LauncherError> {
        self.engine
            .index_document(property_id, document)
            .map_err(|e| LauncherError::Internal(format!("Index error: {}", e)))
    }

    /// Remove an entity from the index.
    pub fn remove_entity(&self, property_id: &str, entity_id: &str) -> Result<(), LauncherError> {
        self.engine
            .delete_document(property_id, entity_id)
            .map_err(|e| LauncherError::Internal(format!("Delete error: {}", e)))
    }

    /// Update a unit in the index (call after unit create/update).
    pub async fn sync_unit(&self, pool: &PgPool, property_id: &str, unit_id: &str) -> Result<(), LauncherError> {
        let row = sqlx::query_as::<_, UnitRowForIndex>(
            r#"
            WITH unit_residents AS (
                SELECT
                    r.unit_id,
                    STRING_AGG(pe.first_name || ' ' || pe.last_name, ' ') as resident_names
                FROM residents r
                JOIN persons pe ON r.person_id = pe.id
                WHERE r.status = 'current'
                GROUP BY r.unit_id
            ),
            unit_buildings AS (
                SELECT
                    uc.unit_id,
                    STRING_AGG(ucv.display_name, ' ') as building_names
                FROM unit_categories uc
                JOIN unit_category_values ucv ON uc.value_id = ucv.id
                JOIN unit_category_types uct ON uc.type_id = uct.id
                WHERE uct.name = 'building'
                GROUP BY uc.unit_id
            )
            SELECT
                u.id,
                u.label,
                u.status,
                ub.building_names as building_name,
                ur.resident_names
            FROM units u
            LEFT JOIN unit_residents ur ON u.id = ur.unit_id
            LEFT JOIN unit_buildings ub ON u.id = ub.unit_id
            WHERE u.id = $1 AND u.property_id = $2 AND u.status = 'active'
            "#,
        )
        .bind(unit_id)
        .bind(property_id)
        .fetch_optional(pool)
        .await
        .map_err(LauncherError::Database)?;

        match row {
            Some(r) => {
                let unit = SearchableUnit {
                    id: r.id,
                    label: r.label,
                    status: r.status,
                    building_name: r.building_name,
                    resident_names: r.resident_names,
                    property_id: property_id.to_string(),
                };
                self.index_entity(property_id, Document::from_searchable(&unit))
            }
            None => {
                self.remove_entity(property_id, unit_id)
            }
        }
    }

    /// Update a person in the index (call after person create/update).
    pub async fn sync_person(&self, pool: &PgPool, property_id: &str, person_id: &str) -> Result<(), LauncherError> {
        let row = sqlx::query_as::<_, PersonRow>(
            r#"
            SELECT
                p.id,
                p.first_name,
                p.last_name,
                p.email,
                p.phone,
                p.type as person_type,
                u.label as unit_label
            FROM persons p
            LEFT JOIN person_unit_links pul ON p.id = pul.person_id AND pul.is_primary = true
            LEFT JOIN units u ON pul.unit_id = u.id
            WHERE p.id = $1 AND p.property_id = $2
            "#,
        )
        .bind(person_id)
        .bind(property_id)
        .fetch_optional(pool)
        .await
        .map_err(LauncherError::Database)?;

        match row {
            Some(r) => {
                let name = format!(
                    "{} {}",
                    r.first_name.as_deref().unwrap_or(""),
                    r.last_name.as_deref().unwrap_or("")
                )
                .trim()
                .to_string();

                let subtitle = r.unit_label.unwrap_or_else(|| {
                    r.email.clone().unwrap_or_else(|| r.phone.clone().unwrap_or_default())
                });

                let mut doc = Document::new(
                    "person",
                    &r.id,
                    &name,
                    format!("/persons/{}", r.id),
                    "user",
                )
                .with_subtitle(subtitle)
                .with_keyword("type", r.person_type.unwrap_or_default());

                let mut body_parts = Vec::new();
                if let Some(email) = &r.email {
                    body_parts.push(email.clone());
                }
                if let Some(phone) = &r.phone {
                    body_parts.push(phone.clone());
                }
                if !body_parts.is_empty() {
                    doc = doc.with_body(body_parts.join(" "));
                }

                self.index_entity(property_id, doc)
            }
            None => {
                self.remove_entity(property_id, person_id)
            }
        }
    }

    async fn fetch_units(&self, pool: &PgPool, property_id: &str) -> Result<Vec<Document>, LauncherError> {
        let rows = sqlx::query_as::<_, UnitRowForIndex>(
            r#"
            WITH unit_residents AS (
                SELECT
                    r.unit_id,
                    STRING_AGG(pe.first_name || ' ' || pe.last_name, ' ') as resident_names
                FROM residents r
                JOIN persons pe ON r.person_id = pe.id
                WHERE r.status = 'current'
                GROUP BY r.unit_id
            ),
            unit_buildings AS (
                SELECT
                    uc.unit_id,
                    STRING_AGG(ucv.display_name, ' ') as building_names
                FROM unit_categories uc
                JOIN unit_category_values ucv ON uc.value_id = ucv.id
                JOIN unit_category_types uct ON uc.type_id = uct.id
                WHERE uct.name = 'building'
                GROUP BY uc.unit_id
            )
            SELECT
                u.id,
                u.label,
                u.status,
                ub.building_names as building_name,
                ur.resident_names
            FROM units u
            LEFT JOIN unit_residents ur ON u.id = ur.unit_id
            LEFT JOIN unit_buildings ub ON u.id = ub.unit_id
            WHERE u.property_id = $1 AND u.status = 'active'
            "#,
        )
        .bind(property_id)
        .fetch_all(pool)
        .await
        .map_err(LauncherError::Database)?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let unit = SearchableUnit {
                    id: r.id,
                    label: r.label,
                    status: r.status,
                    building_name: r.building_name,
                    resident_names: r.resident_names,
                    property_id: property_id.to_string(),
                };
                Document::from_searchable(&unit)
            })
            .collect())
    }

    async fn fetch_persons(&self, pool: &PgPool, property_id: &str) -> Result<Vec<Document>, LauncherError> {
        let rows = sqlx::query_as::<_, PersonRow>(
            r#"
            SELECT
                p.id,
                p.first_name,
                p.last_name,
                p.email,
                p.phone,
                p.type as person_type,
                u.label as unit_label
            FROM persons p
            LEFT JOIN person_unit_links pul ON p.id = pul.person_id AND pul.is_primary = true
            LEFT JOIN units u ON pul.unit_id = u.id
            WHERE p.property_id = $1
            "#,
        )
        .bind(property_id)
        .fetch_all(pool)
        .await
        .map_err(LauncherError::Database)?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let name = format!(
                    "{} {}",
                    r.first_name.as_deref().unwrap_or(""),
                    r.last_name.as_deref().unwrap_or("")
                )
                .trim()
                .to_string();

                let subtitle = r.unit_label.unwrap_or_else(|| {
                    r.email.clone().unwrap_or_else(|| r.phone.clone().unwrap_or_default())
                });

                let mut doc = Document::new(
                    "person",
                    &r.id,
                    &name,
                    format!("/persons/{}", r.id),
                    "user",
                )
                .with_subtitle(subtitle)
                .with_keyword("type", r.person_type.unwrap_or_default());

                // Add email and phone as searchable body
                let mut body_parts = Vec::new();
                if let Some(email) = &r.email {
                    body_parts.push(email.clone());
                }
                if let Some(phone) = &r.phone {
                    body_parts.push(phone.clone());
                }
                if !body_parts.is_empty() {
                    doc = doc.with_body(body_parts.join(" "));
                }

                doc
            })
            .collect())
    }

    async fn fetch_vehicles(&self, pool: &PgPool, property_id: &str) -> Result<Vec<Document>, LauncherError> {
        let rows = sqlx::query_as::<_, VehicleRow>(
            r#"
            SELECT
                v.id,
                v.plate,
                v.make,
                v.model,
                v.color,
                v.year,
                p.first_name,
                p.last_name,
                u.label as unit_label
            FROM parking_vehicles v
            JOIN residents r ON v.resident_id = r.id
            JOIN persons p ON r.person_id = p.id
            JOIN units u ON r.unit_id = u.id
            WHERE u.property_id = $1 AND v.status = 'active'
            "#,
        )
        .bind(property_id)
        .fetch_all(pool)
        .await
        .map_err(LauncherError::Database)?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let owner_name = format!(
                    "{} {}",
                    r.first_name.as_deref().unwrap_or(""),
                    r.last_name.as_deref().unwrap_or("")
                )
                .trim()
                .to_string();

                let subtitle = if let Some(unit) = &r.unit_label {
                    format!("{} - {}", owner_name, unit)
                } else {
                    owner_name.clone()
                };

                let vehicle_desc = [
                    r.year.map(|y| y.to_string()),
                    r.color.clone(),
                    r.make.clone(),
                    r.model.clone(),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ");

                Document::new(
                    "vehicle",
                    &r.id,
                    &r.plate,
                    format!("/parking/vehicles/{}", r.id),
                    "car",
                )
                .with_subtitle(subtitle)
                .with_body(format!("{} {}", vehicle_desc, owner_name))
            })
            .collect())
    }

    async fn fetch_passes(&self, pool: &PgPool, property_id: &str) -> Result<Vec<Document>, LauncherError> {
        let rows = sqlx::query_as::<_, PassRow>(
            r#"
            SELECT
                pp.id,
                pp.pass_code as pass_number,
                pp.status::text,
                pp.category::text as pass_type,
                p.first_name,
                p.last_name,
                u.label as unit_label
            FROM parking_passes pp
            LEFT JOIN residents r ON pp.resident_id = r.id
            LEFT JOIN persons p ON r.person_id = p.id
            LEFT JOIN units u ON pp.unit_id = u.id
            WHERE pp.property_id = $1 AND pp.status = 'active'
            "#,
        )
        .bind(property_id)
        .fetch_all(pool)
        .await
        .map_err(LauncherError::Database)?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let owner_name = format!(
                    "{} {}",
                    r.first_name.as_deref().unwrap_or(""),
                    r.last_name.as_deref().unwrap_or("")
                )
                .trim()
                .to_string();

                let subtitle = if let Some(unit) = &r.unit_label {
                    format!("{} - {}", owner_name, unit)
                } else {
                    owner_name.clone()
                };

                Document::new(
                    "pass",
                    &r.id,
                    &r.pass_number,
                    format!("/parking/passes/{}", r.id),
                    "ticket",
                )
                .with_subtitle(subtitle)
                .with_keyword("status", r.status.clone().unwrap_or_default())
                .with_keyword("type", r.pass_type.clone().unwrap_or_default())
                .with_body(owner_name)
            })
            .collect())
    }

    async fn fetch_prospects(&self, pool: &PgPool, property_id: &str) -> Result<Vec<Document>, LauncherError> {
        let rows = sqlx::query_as::<_, ProspectRow>(
            r#"
            SELECT
                p.id,
                p.stage,
                p.source,
                per.first_name,
                per.last_name,
                per.email,
                per.phone,
                u.name as assigned_to_name
            FROM prospects p
            JOIN persons per ON p.person_id = per.id
            LEFT JOIN users u ON p.assigned_to_id = u.id
            WHERE p.property_id = $1 AND p.stage NOT IN ('moved_in', 'lost')
            "#,
        )
        .bind(property_id)
        .fetch_all(pool)
        .await
        .map_err(LauncherError::Database)?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let name = format!(
                    "{} {}",
                    r.first_name.as_deref().unwrap_or(""),
                    r.last_name.as_deref().unwrap_or("")
                )
                .trim()
                .to_string();

                let stage_display = format_stage(&r.stage);

                let mut doc = Document::new(
                    "prospect",
                    &r.id,
                    &name,
                    format!("/leasing/prospects/{}", r.id),
                    "user-plus",
                )
                .with_subtitle(&stage_display)
                .with_keyword("stage", r.stage.clone());

                if let Some(source) = &r.source {
                    doc = doc.with_keyword("source", source.clone());
                }

                let mut body_parts = Vec::new();
                if let Some(email) = &r.email {
                    body_parts.push(email.clone());
                }
                if let Some(phone) = &r.phone {
                    body_parts.push(phone.clone());
                }
                if let Some(agent) = &r.assigned_to_name {
                    body_parts.push(agent.clone());
                }
                if !body_parts.is_empty() {
                    doc = doc.with_body(body_parts.join(" "));
                }

                doc
            })
            .collect())
    }

    async fn fetch_leases(&self, pool: &PgPool, property_id: &str) -> Result<Vec<Document>, LauncherError> {
        let rows = sqlx::query_as::<_, LeaseRow>(
            r#"
            SELECT
                l.id,
                l.status,
                l.lease_start,
                l.lease_end,
                l.monthly_rent,
                u.label as unit_label,
                (
                    SELECT per.first_name || ' ' || per.last_name
                    FROM lease_occupants lo
                    JOIN persons per ON lo.person_id = per.id
                    WHERE lo.lease_id = l.id AND lo.occupant_type = 'primary'
                    LIMIT 1
                ) as primary_resident_name
            FROM leases l
            JOIN units u ON l.unit_id = u.id
            WHERE l.property_id = $1 AND l.status NOT IN ('voided', 'expired')
            "#,
        )
        .bind(property_id)
        .fetch_all(pool)
        .await
        .map_err(LauncherError::Database)?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let title = match &r.primary_resident_name {
                    Some(name) => format!("{} - Unit {}", name, r.unit_label),
                    None => format!("Unit {}", r.unit_label),
                };

                let status_display = format_lease_status(&r.status);
                let subtitle = format!("{} • ${}/mo", status_display, r.monthly_rent);

                Document::new(
                    "lease",
                    &r.id,
                    &title,
                    format!("/leasing/leases/{}", r.id),
                    "file-text",
                )
                .with_subtitle(&subtitle)
                .with_keyword("status", r.status.clone())
                .with_body(format!(
                    "{} {} {}",
                    r.unit_label,
                    r.primary_resident_name.as_deref().unwrap_or(""),
                    r.lease_start
                ))
            })
            .collect())
    }

    /// Sync a prospect after create/update.
    pub async fn sync_prospect(&self, pool: &PgPool, property_id: &str, prospect_id: &str) -> Result<(), LauncherError> {
        let row = sqlx::query_as::<_, ProspectRow>(
            r#"
            SELECT
                p.id,
                p.stage,
                p.source,
                per.first_name,
                per.last_name,
                per.email,
                per.phone,
                u.name as assigned_to_name
            FROM prospects p
            JOIN persons per ON p.person_id = per.id
            LEFT JOIN users u ON p.assigned_to_id = u.id
            WHERE p.id = $1 AND p.property_id = $2
            "#,
        )
        .bind(prospect_id)
        .bind(property_id)
        .fetch_optional(pool)
        .await
        .map_err(LauncherError::Database)?;

        match row {
            Some(r) => {
                // Don't index moved_in or lost prospects
                if r.stage == "moved_in" || r.stage == "lost" {
                    return self.remove_entity(property_id, prospect_id);
                }

                let name = format!(
                    "{} {}",
                    r.first_name.as_deref().unwrap_or(""),
                    r.last_name.as_deref().unwrap_or("")
                )
                .trim()
                .to_string();

                let stage_display = format_stage(&r.stage);

                let mut doc = Document::new(
                    "prospect",
                    &r.id,
                    &name,
                    format!("/leasing/prospects/{}", r.id),
                    "user-plus",
                )
                .with_subtitle(&stage_display)
                .with_keyword("stage", r.stage.clone());

                if let Some(source) = &r.source {
                    doc = doc.with_keyword("source", source.clone());
                }

                let mut body_parts = Vec::new();
                if let Some(email) = &r.email {
                    body_parts.push(email.clone());
                }
                if let Some(phone) = &r.phone {
                    body_parts.push(phone.clone());
                }
                if let Some(agent) = &r.assigned_to_name {
                    body_parts.push(agent.clone());
                }
                if !body_parts.is_empty() {
                    doc = doc.with_body(body_parts.join(" "));
                }

                self.index_entity(property_id, doc)
            }
            None => self.remove_entity(property_id, prospect_id),
        }
    }

    /// Sync a lease after create/update.
    pub async fn sync_lease(&self, pool: &PgPool, property_id: &str, lease_id: &str) -> Result<(), LauncherError> {
        let row = sqlx::query_as::<_, LeaseRow>(
            r#"
            SELECT
                l.id,
                l.status,
                l.lease_start,
                l.lease_end,
                l.monthly_rent,
                u.label as unit_label,
                (
                    SELECT per.first_name || ' ' || per.last_name
                    FROM lease_occupants lo
                    JOIN persons per ON lo.person_id = per.id
                    WHERE lo.lease_id = l.id AND lo.occupant_type = 'primary'
                    LIMIT 1
                ) as primary_resident_name
            FROM leases l
            JOIN units u ON l.unit_id = u.id
            WHERE l.id = $1 AND l.property_id = $2
            "#,
        )
        .bind(lease_id)
        .bind(property_id)
        .fetch_optional(pool)
        .await
        .map_err(LauncherError::Database)?;

        match row {
            Some(r) => {
                // Don't index voided or expired leases
                if r.status == "voided" || r.status == "expired" {
                    return self.remove_entity(property_id, lease_id);
                }

                let title = match &r.primary_resident_name {
                    Some(name) => format!("{} - Unit {}", name, r.unit_label),
                    None => format!("Unit {}", r.unit_label),
                };

                let status_display = format_lease_status(&r.status);
                let subtitle = format!("{} • ${}/mo", status_display, r.monthly_rent);

                let doc = Document::new(
                    "lease",
                    &r.id,
                    &title,
                    format!("/leasing/leases/{}", r.id),
                    "file-text",
                )
                .with_subtitle(&subtitle)
                .with_keyword("status", r.status.clone())
                .with_body(format!(
                    "{} {} {}",
                    r.unit_label,
                    r.primary_resident_name.as_deref().unwrap_or(""),
                    r.lease_start
                ));

                self.index_entity(property_id, doc)
            }
            None => self.remove_entity(property_id, lease_id),
        }
    }

    /// Sync a vehicle after create/update.
    pub async fn sync_vehicle(&self, pool: &PgPool, property_id: &str, vehicle_id: &str) -> Result<(), LauncherError> {
        let row = sqlx::query_as::<_, VehicleRow>(
            r#"
            SELECT
                v.id,
                v.plate,
                v.make,
                v.model,
                v.color,
                v.year,
                p.first_name,
                p.last_name,
                u.label as unit_label
            FROM parking_vehicles v
            JOIN residents r ON v.resident_id = r.id
            JOIN persons p ON r.person_id = p.id
            JOIN units u ON r.unit_id = u.id
            WHERE v.id = $1 AND u.property_id = $2 AND v.status = 'active'
            "#,
        )
        .bind(vehicle_id)
        .bind(property_id)
        .fetch_optional(pool)
        .await
        .map_err(LauncherError::Database)?;

        match row {
            Some(r) => {
                let owner_name = format!(
                    "{} {}",
                    r.first_name.as_deref().unwrap_or(""),
                    r.last_name.as_deref().unwrap_or("")
                )
                .trim()
                .to_string();

                let subtitle = if let Some(unit) = &r.unit_label {
                    format!("{} - {}", owner_name, unit)
                } else {
                    owner_name.clone()
                };

                let vehicle_desc = [
                    r.year.map(|y| y.to_string()),
                    r.color.clone(),
                    r.make.clone(),
                    r.model.clone(),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ");

                let doc = Document::new(
                    "vehicle",
                    &r.id,
                    &r.plate,
                    format!("/parking/vehicles/{}", r.id),
                    "car",
                )
                .with_subtitle(subtitle)
                .with_body(format!("{} {}", vehicle_desc, owner_name));

                self.index_entity(property_id, doc)
            }
            None => self.remove_entity(property_id, vehicle_id),
        }
    }

    /// Sync a pass after create/update.
    pub async fn sync_pass(&self, pool: &PgPool, property_id: &str, pass_id: &str) -> Result<(), LauncherError> {
        let row = sqlx::query_as::<_, PassRow>(
            r#"
            SELECT
                pp.id,
                pp.pass_code as pass_number,
                pp.status::text,
                pp.category::text as pass_type,
                p.first_name,
                p.last_name,
                u.label as unit_label
            FROM parking_passes pp
            LEFT JOIN residents r ON pp.resident_id = r.id
            LEFT JOIN persons p ON r.person_id = p.id
            LEFT JOIN units u ON pp.unit_id = u.id
            WHERE pp.id = $1 AND pp.property_id = $2
            "#,
        )
        .bind(pass_id)
        .bind(property_id)
        .fetch_optional(pool)
        .await
        .map_err(LauncherError::Database)?;

        match row {
            Some(r) => {
                let owner_name = format!(
                    "{} {}",
                    r.first_name.as_deref().unwrap_or(""),
                    r.last_name.as_deref().unwrap_or("")
                )
                .trim()
                .to_string();

                let subtitle = if let Some(unit) = &r.unit_label {
                    format!("{} - {}", owner_name, unit)
                } else {
                    owner_name.clone()
                };

                let doc = Document::new(
                    "pass",
                    &r.id,
                    &r.pass_number,
                    format!("/parking/passes/{}", r.id),
                    "ticket",
                )
                .with_subtitle(subtitle)
                .with_keyword("status", r.status.clone().unwrap_or_default())
                .with_keyword("type", r.pass_type.clone().unwrap_or_default())
                .with_body(owner_name);

                self.index_entity(property_id, doc)
            }
            None => self.remove_entity(property_id, pass_id),
        }
    }
}

impl Default for TantivyService {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(sqlx::FromRow)]
struct UnitRowForIndex {
    id: String,
    label: String,
    status: Option<String>,
    building_name: Option<String>,
    resident_names: Option<String>,
}

#[derive(sqlx::FromRow)]
struct PersonRow {
    id: String,
    first_name: Option<String>,
    last_name: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    person_type: Option<String>,
    unit_label: Option<String>,
}

#[derive(sqlx::FromRow)]
struct VehicleRow {
    id: String,
    plate: String,
    make: Option<String>,
    model: Option<String>,
    color: Option<String>,
    year: Option<i32>,
    first_name: Option<String>,
    last_name: Option<String>,
    unit_label: Option<String>,
}

#[derive(sqlx::FromRow)]
struct PassRow {
    id: String,
    pass_number: String,
    status: Option<String>,
    pass_type: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
    unit_label: Option<String>,
}

#[derive(sqlx::FromRow)]
struct ProspectRow {
    id: String,
    stage: String,
    source: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    assigned_to_name: Option<String>,
}

#[derive(sqlx::FromRow)]
struct LeaseRow {
    id: String,
    status: String,
    lease_start: chrono::NaiveDate,
    lease_end: chrono::NaiveDate,
    monthly_rent: String,
    unit_label: String,
    primary_resident_name: Option<String>,
}

fn format_stage(stage: &str) -> String {
    match stage {
        "lead" => "Lead".to_string(),
        "contacted" => "Contacted".to_string(),
        "tour_scheduled" => "Tour Scheduled".to_string(),
        "tour_complete" => "Tour Complete".to_string(),
        "application" => "Application".to_string(),
        "approved" => "Approved".to_string(),
        "lease_sent" => "Lease Sent".to_string(),
        "signed" => "Signed".to_string(),
        "moved_in" => "Moved In".to_string(),
        "lost" => "Lost".to_string(),
        _ => stage.to_string(),
    }
}

fn format_lease_status(status: &str) -> String {
    match status {
        "draft" => "Draft".to_string(),
        "sent" => "Sent".to_string(),
        "viewed" => "Viewed".to_string(),
        "pending_approval" => "Pending Approval".to_string(),
        "executed" => "Executed".to_string(),
        "expired" => "Expired".to_string(),
        "voided" => "Voided".to_string(),
        _ => status.to_string(),
    }
}

fn entity_type_to_str(entity_type: EntityType) -> &'static str {
    match entity_type {
        EntityType::Unit => "unit",
        EntityType::Person => "person",
        EntityType::Vehicle => "vehicle",
        EntityType::Pass => "pass",
        EntityType::GuestPass => "guest_pass",
        EntityType::Setting => "setting",
        EntityType::Command => "command",
        EntityType::Lease => "lease",
        EntityType::Prospect => "prospect",
        EntityType::TeamMember => "team_member",
    }
}

fn str_to_entity_type(s: &str) -> EntityType {
    match s {
        "unit" => EntityType::Unit,
        "person" => EntityType::Person,
        "vehicle" => EntityType::Vehicle,
        "pass" => EntityType::Pass,
        "guest_pass" => EntityType::GuestPass,
        "setting" => EntityType::Setting,
        "command" => EntityType::Command,
        "lease" => EntityType::Lease,
        "prospect" => EntityType::Prospect,
        "team_member" => EntityType::TeamMember,
        _ => EntityType::Unit, // fallback
    }
}

impl From<SearchHit> for SearchResult {
    fn from(hit: SearchHit) -> Self {
        let entity_type = str_to_entity_type(&hit.document.entity_type);

        SearchResult {
            id: hit.document.id,
            title: hit.document.title,
            subtitle: hit.document.subtitle,
            entity_type,
            icon: entity_type.icon(),
            href: hit.document.href,
            score: hit.score as f64,
            match_reason: Some("tantivy".to_string()),
            deep_paths: Vec::new(),
            context_hint: None,
        }
    }
}
