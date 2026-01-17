# CRM Example Implementation

This directory contains example implementations from a property management CRM system.
Use these as reference for building your own integrations.

## Structure

```
crm/
├── providers/           # Search providers for CRM entities
│   ├── core.rs          # Units, People, Settings
│   ├── parking.rs       # Vehicles, Passes
│   ├── leasing.rs       # Leases
│   └── team.rs          # Team members
├── searchable/          # Tantivy searchable implementations
│   ├── units.rs
│   ├── persons.rs
│   ├── vehicles.rs
│   ├── passes.rs
│   ├── prospects.rs
│   └── leases.rs
└── deep_paths.rs        # Navigation shortcuts for each entity type
```

## Entity Types

This CRM example defines the following entity types:

| Type | Description | Icon |
|------|-------------|------|
| `unit` | Rental units/apartments | `home` |
| `person` | Residents, staff, vendors | `user` |
| `vehicle` | Registered vehicles | `car` |
| `pass` | Parking passes | `ticket` |
| `lease` | Lease documents | `file-text` |
| `team_member` | Staff members | `users` |
| `prospect` | Potential residents | `user-plus` |

## Using as a Template

1. Copy the provider structure for your domain
2. Update entity types to match your data model
3. Implement the `SearchProvider` trait for each provider
4. Register providers with your `SearchRegistry`

```rust
use launcher::{SearchRegistry, SearchProvider};

let mut registry = SearchRegistry::new();
registry.register(Arc::new(YourEntityProvider::new()));
```

## Database Queries

The providers use PostgreSQL with `pg_trgm` for fuzzy matching:

```sql
-- Example: Search units
SELECT id, label, property_name
FROM units
WHERE property_id = $1
  AND (
    label ILIKE $2 || '%'
    OR label % $3  -- trigram similarity
  )
ORDER BY similarity(label, $3) DESC
LIMIT $4
```

Ensure you have the `pg_trgm` extension enabled:

```sql
CREATE EXTENSION IF NOT EXISTS pg_trgm;
CREATE INDEX units_label_trgm ON units USING gin (label gin_trgm_ops);
```
