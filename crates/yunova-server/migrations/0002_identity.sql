-- One installation is one server. IDs remain stable across service restarts.
CREATE TABLE servers (
    id UUID PRIMARY KEY,
    singleton BOOLEAN NOT NULL DEFAULT TRUE UNIQUE CHECK (singleton),
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
    login_window TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    login_attempts INTEGER NOT NULL DEFAULT 0 CHECK (login_attempts >= 0)
);
CREATE TABLE users (
    id UUID PRIMARY KEY,
    server_id UUID NOT NULL REFERENCES servers(id),
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 200),
    password_hash TEXT NOT NULL,
    is_admin BOOLEAN NOT NULL DEFAULT FALSE,
    is_disabled BOOLEAN NOT NULL DEFAULT FALSE,
    is_hidden BOOLEAN NOT NULL DEFAULT TRUE,
    failed_login_attempts INTEGER NOT NULL DEFAULT 0 CHECK (failed_login_attempts >= 0),
    locked_until TIMESTAMPTZ,
    UNIQUE (server_id, id)
);
CREATE UNIQUE INDEX users_server_name ON users (server_id, lower(name));
CREATE TABLE devices (
    id UUID PRIMARY KEY,
    server_id UUID NOT NULL REFERENCES servers(id),
    device_id TEXT NOT NULL CHECK (length(device_id) BETWEEN 1 AND 256),
    client TEXT NOT NULL CHECK (length(client) BETWEEN 1 AND 256),
    device_name TEXT NOT NULL CHECK (length(device_name) BETWEEN 1 AND 256),
    version TEXT NOT NULL CHECK (length(version) BETWEEN 1 AND 128),
    UNIQUE (server_id, device_id),
    UNIQUE (server_id, id)
);
CREATE TABLE user_tokens (
    id UUID PRIMARY KEY,
    server_id UUID NOT NULL REFERENCES servers(id),
    user_id UUID NOT NULL,
    device_id UUID NOT NULL,
    token_hash TEXT NOT NULL UNIQUE CHECK (length(token_hash) = 64),
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    expires_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP + INTERVAL '30 days',
    revoked_at TIMESTAMPTZ,
    UNIQUE (server_id, id),
    FOREIGN KEY (server_id, user_id) REFERENCES users(server_id, id),
    FOREIGN KEY (server_id, device_id) REFERENCES devices(server_id, id)
);
CREATE INDEX user_tokens_lookup ON user_tokens (server_id, token_hash) WHERE revoked_at IS NULL;
CREATE TABLE sessions (
    id UUID PRIMARY KEY,
    server_id UUID NOT NULL REFERENCES servers(id),
    user_id UUID NOT NULL,
    token_id UUID NOT NULL,
    device_id UUID NOT NULL,
    started_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    ended_at TIMESTAMPTZ,
    FOREIGN KEY (server_id, user_id) REFERENCES users(server_id, id),
    FOREIGN KEY (server_id, token_id) REFERENCES user_tokens(server_id, id),
    FOREIGN KEY (server_id, device_id) REFERENCES devices(server_id, id)
);
CREATE INDEX sessions_token ON sessions(server_id, token_id) WHERE ended_at IS NULL;
-- PostgreSQL 18 内置 UUID；只在显式迁移时建立安装身份。
INSERT INTO servers(id,name) VALUES (gen_random_uuid(),'Yunova Media');
