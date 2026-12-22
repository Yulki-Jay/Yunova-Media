-- M3 dynamic collections and metadata fields. 0009 is already published; keep this forward-only.
ALTER TABLE media_versions
    ADD COLUMN reference_uri TEXT CHECK (reference_uri IS NULL OR length(reference_uri) <= 8192);

ALTER TABLE media_items
    ADD COLUMN release_year INTEGER CHECK (release_year IS NULL OR release_year BETWEEN 1800 AND 3000),
    ADD COLUMN country_codes TEXT[] NOT NULL DEFAULT '{}',
    ADD COLUMN languages TEXT[] NOT NULL DEFAULT '{}',
    ADD COLUMN genres TEXT[] NOT NULL DEFAULT '{}',
    ADD COLUMN actor_names TEXT[] NOT NULL DEFAULT '{}',
    ADD COLUMN community_rating DOUBLE PRECISION CHECK (community_rating IS NULL OR (community_rating >= 0 AND community_rating <= 10)),
    ADD COLUMN hdr BOOLEAN NOT NULL DEFAULT FALSE;

CREATE TABLE media_collections (
    id UUID PRIMARY KEY,
    server_id UUID NOT NULL REFERENCES servers(id),
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
    definition JSONB NOT NULL CHECK (jsonb_typeof(definition) = 'object'),
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (server_id,id),
    UNIQUE (server_id,name)
);

CREATE INDEX media_collections_server_name ON media_collections(server_id,name,id);
