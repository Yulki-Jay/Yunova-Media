-- M3 Google Drive OAuth lifecycle state; keep published migrations immutable.
ALTER TABLE media_source_connections
    ADD COLUMN oauth_state TEXT CHECK (oauth_state IS NULL OR length(oauth_state) <= 512),
    ADD COLUMN oauth_expires_at TIMESTAMPTZ;


ALTER TABLE media_source_connections
    ADD COLUMN drive_page_token TEXT CHECK (drive_page_token IS NULL OR length(drive_page_token) <= 4096),
    ADD COLUMN drive_sync_cursor TEXT CHECK (drive_sync_cursor IS NULL OR length(drive_sync_cursor) <= 4096);


ALTER TABLE media_source_connections
    ADD COLUMN client_secret_ciphertext TEXT CHECK (client_secret_ciphertext IS NULL OR length(client_secret_ciphertext) <= 16384);
