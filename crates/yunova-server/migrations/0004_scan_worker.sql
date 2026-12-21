CREATE INDEX task_queue_kind_lease_idx ON task_queue(kind, lease_until) WHERE status='running';
CREATE INDEX task_queue_kind_claim_idx ON task_queue(kind, priority DESC, available_at, created_at, id) WHERE status='queued';
ALTER TABLE scan_runs ADD COLUMN task_id UUID REFERENCES task_queue(id) ON DELETE SET NULL;
CREATE UNIQUE INDEX scan_runs_task_id_uq ON scan_runs(task_id) WHERE task_id IS NOT NULL;
