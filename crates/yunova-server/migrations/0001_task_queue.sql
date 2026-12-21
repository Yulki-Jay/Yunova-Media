CREATE TABLE IF NOT EXISTS task_queue (
    id UUID PRIMARY KEY,
    kind TEXT NOT NULL CHECK (length(kind) > 0),
    payload JSONB NOT NULL,
    status TEXT NOT NULL DEFAULT 'queued'
        CHECK (status IN ('queued', 'running', 'succeeded', 'failed')),
    priority INTEGER NOT NULL DEFAULT 0,
    available_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0),
    max_attempts INTEGER NOT NULL DEFAULT 3 CHECK (max_attempts > 0),
    lease_owner TEXT,
    lease_until TIMESTAMPTZ,
    last_error TEXT,
    dedupe_key TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    CHECK ((status = 'running') = (lease_owner IS NOT NULL AND lease_until IS NOT NULL)),
    CHECK (status <> 'running' OR lease_until > created_at)
);

-- A null key opts out of deduplication. A non-null key is unique per kind forever,
-- so retries and terminal states cannot create a second logical task.
CREATE UNIQUE INDEX IF NOT EXISTS task_queue_kind_dedupe_key_uq
    ON task_queue (kind, dedupe_key)
    WHERE dedupe_key IS NOT NULL;

CREATE INDEX IF NOT EXISTS task_queue_claim_idx
    ON task_queue (priority DESC, available_at ASC, created_at ASC, id)
    WHERE status = 'queued';

CREATE INDEX IF NOT EXISTS task_queue_lease_idx
    ON task_queue (lease_until)
    WHERE status = 'running';

CREATE INDEX IF NOT EXISTS task_queue_status_updated_idx
    ON task_queue (status, updated_at);
