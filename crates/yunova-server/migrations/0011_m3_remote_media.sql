-- M3 remote media mounts; keep 0010 immutable after publication.
ALTER TABLE media_sources
    ADD COLUMN connection_id UUID REFERENCES media_source_connections(id);

CREATE INDEX media_sources_connection ON media_sources(server_id, connection_id);
