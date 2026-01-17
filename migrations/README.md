# Smart Launcher Migrations

This directory contains SQL migrations for the Smart Launcher.

## Running Migrations

### Using sqlx-cli

```bash
# Install sqlx-cli if you haven't already
cargo install sqlx-cli

# Run migrations
sqlx migrate run --database-url $DATABASE_URL
```

### Using psql

```bash
psql $DATABASE_URL -f migrations/001_launcher_tables.sql
```

### Manual execution

You can also copy the SQL from each migration file and run it directly in your database client.

## Migration Files

| File | Description |
|------|-------------|
| `001_launcher_tables.sql` | Creates core tables for search tracking and access logging |

## Schema Overview

### `launcher_searches`

Tracks search queries and their outcomes to learn from user selections.

| Column | Type | Description |
|--------|------|-------------|
| `id` | UUID | Primary key |
| `user_id` | UUID | User who performed the search |
| `scope_id` | TEXT | Scope/organization context |
| `query` | TEXT | Search query string |
| `selected_id` | TEXT | ID of selected result (nullable) |
| `selected_type` | TEXT | Type of selected result (nullable) |
| `result_count` | INTEGER | Number of results returned |
| `created_at` | TIMESTAMPTZ | When the search occurred |

### `launcher_access_log`

Tracks entity access events for frecency-based ranking.

| Column | Type | Description |
|--------|------|-------------|
| `id` | UUID | Primary key |
| `user_id` | UUID | User who accessed the entity |
| `scope_id` | TEXT | Scope/organization context |
| `entity_type` | TEXT | Type of entity accessed |
| `entity_id` | TEXT | ID of entity accessed |
| `access_type` | TEXT | Type of access (view, edit, etc.) |
| `created_at` | TIMESTAMPTZ | When the access occurred |

## Data Retention

The launcher includes a cleanup job that removes old data. By default:
- Search records older than 90 days are deleted
- Access logs older than 90 days are deleted

You can configure retention by calling `cleanup_old_data(pool, retention_days)`.
