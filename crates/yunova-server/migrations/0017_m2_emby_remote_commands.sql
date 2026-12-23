-- Durable, target-scoped Emby server-to-client WebSocket commands.
-- sessions.id is globally unique, but PostgreSQL requires matching composite keys
-- for the server-scoped command foreign keys below.
ALTER TABLE sessions
    ADD CONSTRAINT sessions_server_id_id_unique
    UNIQUE (server_id, id);
ALTER TABLE sessions
    ADD CONSTRAINT sessions_server_id_id_device_user_unique
    UNIQUE (server_id, id, device_id, user_id);

CREATE TABLE emby_remote_commands (
    id UUID PRIMARY KEY,
    server_id UUID NOT NULL,
    user_id UUID NOT NULL,
    session_id UUID NOT NULL,
    device_id UUID NOT NULL,
    message_type TEXT NOT NULL CHECK (length(message_type) BETWEEN 1 AND 64),
    data JSONB NOT NULL CHECK (jsonb_typeof(data) IN ('object','array','string','number','boolean','null')),
    status TEXT NOT NULL DEFAULT 'queued'
        CHECK (status IN ('queued','delivering','sent','expired')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp(),
    expires_at TIMESTAMPTZ NOT NULL DEFAULT clock_timestamp() + INTERVAL '60 seconds',
    delivered_at TIMESTAMPTZ,
    delivery_owner UUID,
    lease_until TIMESTAMPTZ,
    CHECK (expires_at > created_at),
    CHECK (delivered_at IS NULL OR delivered_at >= created_at),
    FOREIGN KEY (server_id, session_id)
        REFERENCES sessions(server_id, id) ON DELETE CASCADE,
    FOREIGN KEY (server_id, session_id, device_id, user_id)
        REFERENCES sessions(server_id, id, device_id, user_id) ON DELETE CASCADE,
    CHECK (
        (status = 'delivering' AND delivery_owner IS NOT NULL AND lease_until IS NOT NULL)
        OR (status <> 'delivering' AND delivery_owner IS NULL AND lease_until IS NULL)
    ),
    CHECK ((status = 'sent') = (delivered_at IS NOT NULL))
);

CREATE INDEX emby_remote_commands_pending
    ON emby_remote_commands(session_id, status, created_at, id)
    WHERE status IN ('queued','delivering');
CREATE UNIQUE INDEX emby_remote_commands_one_inflight_per_session
    ON emby_remote_commands(session_id)
    WHERE status='delivering';
CREATE INDEX emby_remote_commands_expiry
    ON emby_remote_commands(expires_at)
    WHERE status IN ('queued','delivering');
CREATE INDEX emby_remote_commands_retention
    ON emby_remote_commands ((COALESCE(delivered_at, expires_at)))
    WHERE status IN ('sent','expired');
