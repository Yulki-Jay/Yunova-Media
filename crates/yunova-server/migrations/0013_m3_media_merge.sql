-- M3 cross-source merge and metadata provenance.
ALTER TABLE media_items
    ADD COLUMN normalized_title TEXT CHECK (normalized_title IS NULL OR length(normalized_title) <= 1024),
    ADD COLUMN metadata_source TEXT CHECK (metadata_source IS NULL OR length(metadata_source) <= 128),
    ADD COLUMN metadata_locked BOOLEAN NOT NULL DEFAULT FALSE;

CREATE INDEX media_items_server_normalized_title ON media_items(server_id, normalized_title, id);

CREATE TABLE media_item_aliases (
    server_id UUID NOT NULL REFERENCES servers(id),
    item_id UUID NOT NULL REFERENCES media_items(id) ON DELETE CASCADE,
    alias TEXT NOT NULL CHECK (length(alias) BETWEEN 1 AND 1024),
    normalized_alias TEXT NOT NULL CHECK (length(normalized_alias) BETWEEN 1 AND 1024),
    source TEXT NOT NULL DEFAULT 'local' CHECK (length(source) BETWEEN 1 AND 128),
    UNIQUE (server_id,item_id,normalized_alias),
    FOREIGN KEY (server_id,item_id) REFERENCES media_items(server_id,id) ON DELETE CASCADE
);

CREATE INDEX media_item_aliases_lookup ON media_item_aliases(server_id,normalized_alias,item_id);
