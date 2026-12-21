ALTER TABLE media_versions
    ADD COLUMN duration_ms BIGINT,
    ADD COLUMN video_codec TEXT,
    ADD COLUMN audio_codec TEXT,
    ADD COLUMN width INTEGER,
    ADD COLUMN height INTEGER;

CREATE INDEX task_queue_probe_claim_idx ON task_queue(kind, priority DESC, available_at, created_at, id) WHERE status='queued';
