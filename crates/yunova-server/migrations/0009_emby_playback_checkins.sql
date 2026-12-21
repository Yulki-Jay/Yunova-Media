CREATE TABLE user_item_data (
    server_id UUID NOT NULL,
    user_id UUID NOT NULL,
    item_id UUID NOT NULL,
    played BOOLEAN NOT NULL DEFAULT FALSE,
    play_count INTEGER NOT NULL DEFAULT 0 CHECK (play_count >= 0),
    last_played_at TIMESTAMPTZ,
    PRIMARY KEY (server_id,user_id,item_id),
    FOREIGN KEY (server_id,user_id) REFERENCES users(server_id,id),
    FOREIGN KEY (server_id,item_id) REFERENCES media_items(server_id,id)
);

-- Emby PlaySessionId is opaque; scope its mapping to the authenticated client.
CREATE TABLE playback_session_aliases (
    server_id UUID NOT NULL,
    user_id UUID NOT NULL,
    device_id UUID NOT NULL,
    play_session_id TEXT NOT NULL CHECK (length(play_session_id) BETWEEN 1 AND 256),
    session_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY (server_id,user_id,device_id,play_session_id),
    UNIQUE (session_id)
);

ALTER TABLE playback_sessions
    ADD COLUMN audio_stream_index INTEGER CHECK (audio_stream_index IS NULL OR audio_stream_index >= 0),
    ADD COLUMN subtitle_stream_index INTEGER CHECK (subtitle_stream_index IS NULL OR subtitle_stream_index >= 0),
    ADD COLUMN play_method TEXT,
    ADD CONSTRAINT playback_sessions_alias_scope_unique
        UNIQUE (server_id,user_id,device_id,id);

ALTER TABLE playback_session_aliases
    ADD CONSTRAINT playback_session_aliases_user_fk
        FOREIGN KEY (server_id,user_id) REFERENCES users(server_id,id),
    ADD CONSTRAINT playback_session_aliases_device_fk
        FOREIGN KEY (server_id,device_id) REFERENCES devices(server_id,id),
    ADD CONSTRAINT playback_session_aliases_session_fk
        FOREIGN KEY (server_id,user_id,device_id,session_id)
        REFERENCES playback_sessions(server_id,user_id,device_id,id) ON DELETE CASCADE;
