-- M3 metadata provenance and poster/backdrop references; provider URLs stay as identifiers.
ALTER TABLE media_items
    ADD COLUMN tmdb_id BIGINT CHECK (tmdb_id IS NULL OR tmdb_id > 0),
    ADD COLUMN original_title TEXT CHECK (original_title IS NULL OR length(original_title) <= 1024),
    ADD COLUMN overview TEXT CHECK (overview IS NULL OR length(overview) <= 8192),
    ADD COLUMN poster_path TEXT CHECK (poster_path IS NULL OR (length(poster_path) <= 512 AND left(poster_path,1) = '/')),
    ADD COLUMN backdrop_path TEXT CHECK (backdrop_path IS NULL OR (length(backdrop_path) <= 512 AND left(backdrop_path,1) = '/'));

CREATE UNIQUE INDEX media_items_server_tmdb_id ON media_items(server_id,tmdb_id) WHERE tmdb_id IS NOT NULL;
