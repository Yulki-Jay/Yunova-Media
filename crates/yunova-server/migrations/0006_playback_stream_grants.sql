CREATE TABLE playback_stream_grants (
    id UUID PRIMARY KEY,
    session_id UUID NOT NULL REFERENCES playback_sessions(id) ON DELETE CASCADE,
    server_id UUID NOT NULL REFERENCES servers(id),
    user_id UUID NOT NULL REFERENCES users(id),
    device_id UUID NOT NULL REFERENCES devices(id),
    version_id UUID NOT NULL REFERENCES media_versions(id),
    token_hash TEXT NOT NULL UNIQUE CHECK (length(token_hash) = 64),
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ
);

CREATE INDEX playback_stream_grants_session ON playback_stream_grants(session_id, expires_at) WHERE revoked_at IS NULL;
