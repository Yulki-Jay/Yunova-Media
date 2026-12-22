-- M3 Google Drive OAuth lifecycle state; keep published migrations immutable.
ALTER TABLE media_source_connections
    ADD COLUMN oauth_state TEXT CHECK (oauth_state IS NULL OR length(oauth_state) <= 512),
    ADD COLUMN oauth_expires_at TIMESTAMPTZ;


ALTER TABLE media_source_connections
    ADD COLUMN drive_page_token TEXT CHECK (drive_page_token IS NULL OR length(drive_page_token) <= 4096),
    ADD COLUMN drive_sync_cursor TEXT CHECK (drive_sync_cursor IS NULL OR length(drive_sync_cursor) <= 4096);


ALTER TABLE media_source_connections
    ADD COLUMN client_secret_ciphertext TEXT CHECK (client_secret_ciphertext IS NULL OR length(client_secret_ciphertext) <= 16384);


CREATE TABLE drive_change_cursors (
    connection_id UUID PRIMARY KEY REFERENCES media_source_connections(id) ON DELETE CASCADE,
    server_id UUID NOT NULL REFERENCES servers(id),
    page_token TEXT NOT NULL CHECK (length(page_token) BETWEEN 1 AND 4096),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE drive_change_tombstones (
    connection_id UUID NOT NULL REFERENCES media_source_connections(id) ON DELETE CASCADE,
    file_id TEXT NOT NULL CHECK (length(file_id) BETWEEN 1 AND 512),
    removed_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY(connection_id,file_id)
);
