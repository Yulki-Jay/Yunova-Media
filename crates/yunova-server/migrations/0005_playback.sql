CREATE TABLE playback_sessions (
    id UUID PRIMARY KEY,
    server_id UUID NOT NULL REFERENCES servers(id),
    user_id UUID NOT NULL REFERENCES users(id),
    device_id UUID NOT NULL REFERENCES devices(id),
    item_id UUID NOT NULL REFERENCES media_items(id),
    version_id UUID NOT NULL REFERENCES media_versions(id),
    state TEXT NOT NULL DEFAULT 'playing' CHECK (state IN ('playing','paused','stopped','ended')),
    position_ms BIGINT NOT NULL DEFAULT 0 CHECK (position_ms >= 0),
    duration_ms BIGINT NOT NULL DEFAULT 0 CHECK (duration_ms >= 0),
    sequence BIGINT NOT NULL DEFAULT 0 CHECK (sequence >= 0),
    started_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    last_reported_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    ended_at TIMESTAMPTZ
);

CREATE TABLE playback_progress (
    server_id UUID NOT NULL REFERENCES servers(id),
    user_id UUID NOT NULL REFERENCES users(id),
    item_id UUID NOT NULL REFERENCES media_items(id),
    version_id UUID NOT NULL REFERENCES media_versions(id),
    position_ms BIGINT NOT NULL DEFAULT 0 CHECK (position_ms >= 0),
    duration_ms BIGINT NOT NULL DEFAULT 0 CHECK (duration_ms >= 0),
    sequence BIGINT NOT NULL DEFAULT 0 CHECK (sequence >= 0),
    completed BOOLEAN NOT NULL DEFAULT FALSE,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (server_id,user_id,item_id)
);

CREATE INDEX playback_sessions_user_active ON playback_sessions(server_id,user_id,state,last_reported_at DESC);
