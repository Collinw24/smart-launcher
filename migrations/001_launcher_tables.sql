-- Smart Launcher: Core Tables Migration
--
-- Creates the tables required for the Smart Launcher's adaptive learning system.
-- These tables track user behavior to power personalized search ranking.

CREATE EXTENSION IF NOT EXISTS pg_trgm;

-- Stores search queries and their outcomes for learning
CREATE TABLE launcher_searches (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL,
    scope_id TEXT NOT NULL,
    query TEXT NOT NULL,
    selected_id TEXT,
    selected_type TEXT,
    result_count INTEGER,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- Stores entity access events (views, edits, etc.) for frecency calculation
CREATE TABLE launcher_access_log (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL,
    scope_id TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    access_type TEXT NOT NULL,
    created_at TIMESTAMPTZ DEFAULT NOW()
);

-- Indexes for efficient querying
CREATE INDEX idx_launcher_searches_user ON launcher_searches(user_id, scope_id, created_at DESC);
CREATE INDEX idx_launcher_access_user ON launcher_access_log(user_id, scope_id, created_at DESC);
CREATE INDEX idx_launcher_access_entity ON launcher_access_log(entity_type, entity_id, scope_id);
