CREATE TABLE user_favorites (
    server_id UUID NOT NULL,
    user_id UUID NOT NULL,
    item_id UUID NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    PRIMARY KEY(server_id,user_id,item_id),
    FOREIGN KEY(server_id,user_id) REFERENCES users(server_id,id) ON DELETE CASCADE,
    FOREIGN KEY(server_id,item_id) REFERENCES media_items(server_id,id) ON DELETE CASCADE
);

CREATE INDEX user_favorites_user_created ON user_favorites(server_id,user_id,created_at DESC,item_id);
