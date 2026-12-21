CREATE TABLE media_sources (
    id UUID PRIMARY KEY,
    server_id UUID NOT NULL REFERENCES servers(id),
    root_path TEXT NOT NULL CHECK (length(root_path) BETWEEN 1 AND 4096),
    canonical_root TEXT NOT NULL CHECK (length(canonical_root) BETWEEN 1 AND 4096),
    status TEXT NOT NULL DEFAULT 'online'
        CHECK (status IN ('online', 'offline', 'error')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (server_id, canonical_root),
    UNIQUE (server_id, id)
);

CREATE TABLE scan_runs (
    id UUID PRIMARY KEY,
    source_id UUID NOT NULL REFERENCES media_sources(id),
    generation BIGINT NOT NULL CHECK (generation > 0),
    status TEXT NOT NULL CHECK (status IN ('running', 'succeeded', 'partial', 'failed')),
    root_snapshot TEXT NOT NULL,
    files_seen INTEGER NOT NULL DEFAULT 0 CHECK (files_seen >= 0),
    files_changed INTEGER NOT NULL DEFAULT 0 CHECK (files_changed >= 0),
    files_missing INTEGER NOT NULL DEFAULT 0 CHECK (files_missing >= 0),
    error_code TEXT,
    started_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    finished_at TIMESTAMPTZ,
    UNIQUE (source_id, generation)
);

CREATE TABLE media_items (
    id UUID PRIMARY KEY,
    server_id UUID NOT NULL REFERENCES servers(id),
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 1024),
    media_type TEXT NOT NULL CHECK (media_type IN ('video')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (server_id, id)
);

CREATE TABLE media_versions (
    id UUID PRIMARY KEY,
    item_id UUID REFERENCES media_items(id),
    source_id UUID NOT NULL REFERENCES media_sources(id),
    relative_path TEXT NOT NULL CHECK (length(relative_path) BETWEEN 1 AND 4096),
    file_kind TEXT NOT NULL CHECK (file_kind IN ('video', 'subtitle')),
    size_bytes BIGINT NOT NULL CHECK (size_bytes >= 0),
    mtime_ns BIGINT NOT NULL CHECK (mtime_ns >= 0),
    status TEXT NOT NULL DEFAULT 'available'
        CHECK (status IN ('available', 'missing')),
    probe_status TEXT NOT NULL DEFAULT 'unavailable'
        CHECK (probe_status IN ('pending', 'available', 'unavailable', 'failed')),
    probe_json JSONB,
    last_seen_run_id UUID REFERENCES scan_runs(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE (source_id, relative_path)
);

CREATE INDEX media_sources_server_status ON media_sources(server_id, status);
CREATE INDEX scan_runs_source_started ON scan_runs(source_id, started_at DESC);
CREATE UNIQUE INDEX scan_runs_one_active_per_source ON scan_runs(source_id) WHERE status = 'running';
CREATE INDEX media_items_server_title ON media_items(server_id, title, id);
CREATE INDEX media_versions_source_status ON media_versions(source_id, status);
CREATE INDEX media_versions_item ON media_versions(item_id);
