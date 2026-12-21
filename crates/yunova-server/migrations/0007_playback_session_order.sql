CREATE SEQUENCE playback_session_order_seq;
ALTER TABLE playback_sessions
    ADD COLUMN session_order BIGINT NOT NULL DEFAULT nextval('playback_session_order_seq');

ALTER TABLE playback_progress
    ADD COLUMN session_order BIGINT NOT NULL DEFAULT 0;

CREATE INDEX playback_sessions_order_lookup
    ON playback_sessions(server_id, user_id, item_id, session_order DESC);
