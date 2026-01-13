//! Entity relationship definitions for prefetching.
//!
//! Defines which entities to prefetch when a given entity is accessed.

use sqlx::PgPool;

use crate::search::{EntityType, SearchResult, get_deep_paths};

/// Fetch related entities for prefetching.
/// Returns entities that the user is likely to search for next.
pub async fn get_related_entities(
    pool: &PgPool,
    property_id: &str,
    entity_type: EntityType,
    entity_id: &str,
) -> Vec<SearchResult> {
    match entity_type {
        EntityType::Unit => get_unit_relations(pool, property_id, entity_id).await,
        EntityType::Person => get_person_relations(pool, property_id, entity_id).await,
        EntityType::Vehicle => get_vehicle_relations(pool, entity_id).await,
        EntityType::Pass => get_pass_relations(pool, property_id, entity_id).await,
        EntityType::GuestPass | EntityType::Setting | EntityType::Command | EntityType::Lease | EntityType::TeamMember | EntityType::Prospect => vec![],
    }
}

async fn get_unit_relations(pool: &PgPool, property_id: &str, unit_id: &str) -> Vec<SearchResult> {
    let mut results = Vec::new();

    // Fetch residents of this unit
    let residents = sqlx::query_as::<_, (String, String, String)>(
        r#"
        SELECT p.id, p.first_name, p.last_name
        FROM persons p
        JOIN residents r ON r.person_id = p.id
        WHERE r.unit_id = $1 AND r.status = 'current'
        ORDER BY r.is_primary DESC, p.last_name
        LIMIT 5
        "#,
    )
    .bind(unit_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    for (id, first, last) in residents {
        results.push(SearchResult {
            id: id.clone(),
            entity_type: EntityType::Person,
            title: format!("{} {}", first, last),
            subtitle: None,
            icon: "user",
            href: format!("/people/{}", id),
            score: 0.9,
            match_reason: Some("resident".to_string()),
            deep_paths: get_deep_paths(EntityType::Person),
            context_hint: Some("Resident".to_string()),
        });
    }

    // Fetch vehicles registered to this unit
    let vehicles = sqlx::query_as::<_, (String, String, Option<String>, Option<String>)>(
        r#"
        SELECT v.id, v.plate, v.make, v.model
        FROM parking_vehicles v
        JOIN persons p ON v.person_id = p.id
        JOIN residents r ON r.person_id = p.id
        WHERE r.unit_id = $1 AND r.status = 'current' AND v.property_id = $2
        LIMIT 5
        "#,
    )
    .bind(unit_id)
    .bind(property_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    for (id, plate, make, model) in vehicles {
        let subtitle = match (make, model) {
            (Some(m), Some(md)) => Some(format!("{} {}", m, md)),
            (Some(m), None) => Some(m),
            _ => None,
        };
        results.push(SearchResult {
            id: id.clone(),
            entity_type: EntityType::Vehicle,
            title: plate.to_uppercase(),
            subtitle,
            icon: "car",
            href: format!("/parking/vehicles/{}", id),
            score: 0.85,
            match_reason: Some("unit_vehicle".to_string()),
            deep_paths: get_deep_paths(EntityType::Vehicle),
            context_hint: Some("Registered".to_string()),
        });
    }

    // Fetch active passes for this unit
    let passes = sqlx::query_as::<_, (String, String, String)>(
        r#"
        SELECT pp.id, pp.pass_code, pp.category::text
        FROM parking_passes pp
        WHERE pp.unit_id = $1 AND pp.status = 'active' AND pp.property_id = $2
        ORDER BY pp.created_at DESC
        LIMIT 3
        "#,
    )
    .bind(unit_id)
    .bind(property_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    for (id, code, category) in passes {
        results.push(SearchResult {
            id: id.clone(),
            entity_type: EntityType::Pass,
            title: format!("Pass {}", code),
            subtitle: Some(category),
            icon: "ticket",
            href: format!("/parking/passes/{}", id),
            score: 0.8,
            match_reason: Some("unit_pass".to_string()),
            deep_paths: get_deep_paths(EntityType::Pass),
            context_hint: Some("Active".to_string()),
        });
    }

    results
}

async fn get_person_relations(pool: &PgPool, property_id: &str, person_id: &str) -> Vec<SearchResult> {
    let mut results = Vec::new();

    // Fetch the person's unit
    let unit = sqlx::query_as::<_, (String, String)>(
        r#"
        SELECT u.id, u.label
        FROM units u
        JOIN residents r ON r.unit_id = u.id
        WHERE r.person_id = $1 AND r.status = 'current'
        LIMIT 1
        "#,
    )
    .bind(person_id)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten();

    if let Some((id, label)) = unit {
        results.push(SearchResult {
            id: id.clone(),
            entity_type: EntityType::Unit,
            title: format!("Unit {}", label),
            subtitle: None,
            icon: "home",
            href: format!("/units/{}", id),
            score: 0.9,
            match_reason: Some("residence".to_string()),
            deep_paths: get_deep_paths(EntityType::Unit),
            context_hint: Some("Residence".to_string()),
        });
    }

    // Fetch the person's vehicles
    let vehicles = sqlx::query_as::<_, (String, String, Option<String>, Option<String>)>(
        r#"
        SELECT v.id, v.plate, v.make, v.model
        FROM parking_vehicles v
        WHERE v.person_id = $1 AND v.property_id = $2
        LIMIT 3
        "#,
    )
    .bind(person_id)
    .bind(property_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    for (id, plate, make, model) in vehicles {
        let subtitle = match (make, model) {
            (Some(m), Some(md)) => Some(format!("{} {}", m, md)),
            (Some(m), None) => Some(m),
            _ => None,
        };
        results.push(SearchResult {
            id: id.clone(),
            entity_type: EntityType::Vehicle,
            title: plate.to_uppercase(),
            subtitle,
            icon: "car",
            href: format!("/parking/vehicles/{}", id),
            score: 0.85,
            match_reason: Some("owned".to_string()),
            deep_paths: get_deep_paths(EntityType::Vehicle),
            context_hint: Some("Owner".to_string()),
        });
    }

    results
}

async fn get_vehicle_relations(pool: &PgPool, vehicle_id: &str) -> Vec<SearchResult> {
    let mut results = Vec::new();

    // Fetch the vehicle's owner
    let owner = sqlx::query_as::<_, (String, String, String)>(
        r#"
        SELECT p.id, p.first_name, p.last_name
        FROM persons p
        JOIN parking_vehicles v ON v.person_id = p.id
        WHERE v.id = $1
        "#,
    )
    .bind(vehicle_id)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten();

    if let Some((id, first, last)) = owner {
        results.push(SearchResult {
            id: id.clone(),
            entity_type: EntityType::Person,
            title: format!("{} {}", first, last),
            subtitle: None,
            icon: "user",
            href: format!("/people/{}", id),
            score: 0.9,
            match_reason: Some("owner".to_string()),
            deep_paths: get_deep_paths(EntityType::Person),
            context_hint: Some("Owner".to_string()),
        });
    }

    // Fetch active passes for this vehicle
    let passes = sqlx::query_as::<_, (String, String, String)>(
        r#"
        SELECT pp.id, pp.pass_code, pp.category::text
        FROM parking_passes pp
        WHERE pp.vehicle_id = $1 AND pp.status = 'active'
        ORDER BY pp.created_at DESC
        LIMIT 2
        "#,
    )
    .bind(vehicle_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    for (id, code, category) in passes {
        results.push(SearchResult {
            id: id.clone(),
            entity_type: EntityType::Pass,
            title: format!("Pass {}", code),
            subtitle: Some(category),
            icon: "ticket",
            href: format!("/parking/passes/{}", id),
            score: 0.85,
            match_reason: Some("vehicle_pass".to_string()),
            deep_paths: get_deep_paths(EntityType::Pass),
            context_hint: Some("Active".to_string()),
        });
    }

    results
}

async fn get_pass_relations(pool: &PgPool, property_id: &str, pass_id: &str) -> Vec<SearchResult> {
    let mut results = Vec::new();

    // Fetch the pass's unit
    let unit = sqlx::query_as::<_, (String, String)>(
        r#"
        SELECT u.id, u.label
        FROM units u
        JOIN parking_passes pp ON pp.unit_id = u.id
        WHERE pp.id = $1
        "#,
    )
    .bind(pass_id)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten();

    if let Some((id, label)) = unit {
        results.push(SearchResult {
            id: id.clone(),
            entity_type: EntityType::Unit,
            title: format!("Unit {}", label),
            subtitle: None,
            icon: "home",
            href: format!("/units/{}", id),
            score: 0.9,
            match_reason: Some("pass_unit".to_string()),
            deep_paths: get_deep_paths(EntityType::Unit),
            context_hint: Some("Assigned".to_string()),
        });
    }

    // Fetch the pass's vehicle
    let vehicle = sqlx::query_as::<_, (String, String, Option<String>, Option<String>)>(
        r#"
        SELECT v.id, v.plate, v.make, v.model
        FROM parking_vehicles v
        JOIN parking_passes pp ON pp.vehicle_id = v.id
        WHERE pp.id = $1
        "#,
    )
    .bind(pass_id)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten();

    if let Some((id, plate, make, model)) = vehicle {
        let subtitle = match (make, model) {
            (Some(m), Some(md)) => Some(format!("{} {}", m, md)),
            (Some(m), None) => Some(m),
            _ => None,
        };
        results.push(SearchResult {
            id: id.clone(),
            entity_type: EntityType::Vehicle,
            title: plate.to_uppercase(),
            subtitle,
            icon: "car",
            href: format!("/parking/vehicles/{}", id),
            score: 0.9,
            match_reason: Some("pass_vehicle".to_string()),
            deep_paths: get_deep_paths(EntityType::Vehicle),
            context_hint: Some("Assigned".to_string()),
        });
    }

    let _ = property_id; // May be used for future queries

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entity_type_coverage() {
        // Ensure all entity types are handled in get_related_entities match
        let types = vec![
            EntityType::Unit,
            EntityType::Person,
            EntityType::Vehicle,
            EntityType::Pass,
            EntityType::GuestPass,
            EntityType::Setting,
            EntityType::Command,
            EntityType::Lease,
            EntityType::TeamMember,
        ];

        for t in types {
            // This ensures the match in get_related_entities is exhaustive
            match t {
                EntityType::Unit => {}
                EntityType::Person => {}
                EntityType::Vehicle => {}
                EntityType::Pass => {}
                EntityType::GuestPass | EntityType::Setting | EntityType::Command | EntityType::Lease | EntityType::TeamMember => {}
            }
        }
    }
}
