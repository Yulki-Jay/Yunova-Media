-- M2 remote command receipts and client capabilities.
ALTER TABLE devices
    ADD COLUMN playable_media_types TEXT[] NOT NULL DEFAULT '{}',
    ADD COLUMN supported_commands TEXT[] NOT NULL DEFAULT '{}',
    ADD COLUMN supports_media_control BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN supports_sync BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN capabilities JSONB NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(capabilities) = 'object');

ALTER TABLE playback_sessions
    ADD COLUMN selected_version_id UUID REFERENCES media_versions(id),
    ADD COLUMN requested_command TEXT CHECK (requested_command IS NULL OR length(requested_command) <= 64),
    ADD COLUMN command_payload JSONB NOT NULL DEFAULT '{}' CHECK (jsonb_typeof(command_payload) = 'object');

CREATE INDEX playback_sessions_user_updated ON playback_sessions(server_id,user_id,last_reported_at DESC,id);
