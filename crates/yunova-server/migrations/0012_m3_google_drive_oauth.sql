-- M3 Google Drive OAuth lifecycle state; keep published migrations immutable.
ALTER TABLE media_source_connections
    ADD COLUMN oauth_state TEXT CHECK (oauth_state IS NULL OR length(oauth_state) <= 512),
    ADD COLUMN oauth_expires_at TIMESTAMPTZ;
