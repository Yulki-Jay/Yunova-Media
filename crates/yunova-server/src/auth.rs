//! 本机身份基础；所有 Emby 行为均为等待目标实例差分验证的候选语义。
use std::fmt;

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::{
    Json,
    extract::{FromRequestParts, Query},
    http::{HeaderMap, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::AppState;

static PASSWORD_WORKERS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

#[derive(Clone, Default, PartialEq, Eq)]
pub struct AuthMetadata {
    pub user_id: Option<Uuid>,
    pub client: Option<String>,
    pub device: Option<String>,
    pub device_id: Option<String>,
    pub version: Option<String>,
    pub token: Option<String>,
}

// 认证输入永不通过 Debug 输出凭据或客户端提供的标识。
impl fmt::Debug for AuthMetadata {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AuthMetadata([REDACTED])")
    }
}

#[derive(Debug, Clone)]
pub struct AuthContext {
    pub server_id: Uuid,
    pub user_id: Uuid,
    pub token_id: Uuid,
    pub device_id: Uuid,
    pub is_admin: bool,
}

impl AuthContext {
    pub fn require_admin(&self) -> Result<(), AuthError> {
        if self.is_admin {
            Ok(())
        } else {
            Err(AuthError::Forbidden)
        }
    }

    pub fn require_user(&self, user_id: Uuid) -> Result<(), AuthError> {
        if self.is_admin || self.user_id == user_id {
            Ok(())
        } else {
            Err(AuthError::Forbidden)
        }
    }
}

impl FromRequestParts<AppState> for AuthContext {
    type Rejection = AuthError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let Query(query) =
            Query::<TokenQuery>::try_from_uri(&parts.uri).map_err(|_| AuthError::BadRequest)?;
        if parts.uri.path() == "/embywebsocket"
            && query.device_id.as_deref().is_none_or(|value| {
                value.is_empty() || value.len() > 256 || value.chars().any(char::is_control)
            })
        {
            return Err(AuthError::BadRequest);
        }
        let metadata = parse_credentials(&parts.headers, query.api_key.as_deref())?;
        if parts.uri.path() == "/embywebsocket"
            && metadata
                .device_id
                .as_deref()
                .is_some_and(|value| Some(value) != query.device_id.as_deref())
        {
            return Err(AuthError::Unauthorized);
        }
        // 在访问数据库前拒绝缺失凭据；离线时未授权请求也稳定返回 401。
        if metadata.token.is_none() {
            return Err(AuthError::Unauthorized);
        }
        let server = server(&state.pool).await?;
        authenticate(&state.pool, server.id, &metadata).await
    }
}

#[derive(Deserialize)]
struct TokenQuery {
    api_key: Option<String>,
    #[serde(rename = "deviceId", alias = "device_id")]
    device_id: Option<String>,
}

#[derive(Deserialize)]
pub struct LoginRequest {
    #[serde(rename = "Username", alias = "username")]
    pub username: String,
    #[serde(rename = "Pw", alias = "pw")]
    pub password: String,
}

#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "PascalCase")]
pub struct PublicUser {
    pub id: Uuid,
    pub name: String,
    pub server_id: Uuid,
    pub has_password: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct UserSummary {
    pub id: Uuid,
    pub name: String,
    pub server_id: Uuid,
    pub policy: UserPolicy,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct UserPolicy {
    pub is_administrator: bool,
    pub is_disabled: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct AuthenticationResult {
    pub access_token: String,
    pub server_id: Uuid,
    pub user: UserSummary,
    pub session_info: SessionInfo,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct SessionInfo {
    pub id: Uuid,
    pub user_id: Uuid,
    pub device_id: String,
    pub client: String,
    pub device_name: String,
    pub application_version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthError {
    Unauthorized,
    Forbidden,
    BadRequest,
    Unavailable,
    RateLimited,
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "Invalid credentials"),
            Self::Forbidden => (StatusCode::FORBIDDEN, "Access denied"),
            Self::BadRequest => (StatusCode::BAD_REQUEST, "Invalid request"),
            Self::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, "Service unavailable"),
            Self::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "Try again later"),
        };
        (
            status,
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({"Message": message})),
        )
            .into_response()
    }
}

fn one_header<'a>(headers: &'a HeaderMap, key: &str) -> Result<Option<&'a str>, AuthError> {
    let mut values = headers.get_all(key).iter();
    let value = values
        .next()
        .map(|v| v.to_str().map_err(|_| AuthError::BadRequest))
        .transpose()?;
    if values.next().is_some() {
        return Err(AuthError::BadRequest);
    }
    Ok(value)
}

fn merge_token(target: &mut Option<String>, token: &str) -> Result<(), AuthError> {
    if token.is_empty() || token.len() > 256 || token.chars().any(char::is_control) {
        return Err(AuthError::BadRequest);
    }
    if target.as_deref().is_some_and(|old| old != token) {
        return Err(AuthError::BadRequest);
    }
    *target = Some(token.to_owned());
    Ok(())
}

/// 拒绝歧义来源、重复字段及未知认证 scheme。api_key 只是用户令牌的传输别名，绝不提权。
pub fn parse_credentials(
    headers: &HeaderMap,
    api_key: Option<&str>,
) -> Result<AuthMetadata, AuthError> {
    let primary = one_header(headers, "Authorization")?;
    let alternate = one_header(headers, "X-Emby-Authorization")?;
    if primary.is_some() && alternate.is_some() && primary != alternate {
        return Err(AuthError::BadRequest);
    }
    let mut metadata = AuthMetadata::default();
    if let Some(value) = primary.or(alternate) {
        if value.len() > 4096 {
            return Err(AuthError::BadRequest);
        }
        let (scheme, value) = value.trim().split_once(' ').ok_or(AuthError::BadRequest)?;
        if scheme.eq_ignore_ascii_case("Bearer") {
            merge_token(&mut metadata.token, value.trim())?;
        } else if scheme.eq_ignore_ascii_case("Emby") || scheme.eq_ignore_ascii_case("MediaBrowser")
        {
            let mut fields = std::collections::HashMap::new();
            for field in value.split(',') {
                let (key, raw) = field.trim().split_once('=').ok_or(AuthError::BadRequest)?;
                let key = key.trim().to_ascii_lowercase();
                let raw = raw.trim();
                let parsed = if raw.starts_with('"') {
                    raw.strip_prefix('"')
                        .and_then(|v| v.strip_suffix('"'))
                        .ok_or(AuthError::BadRequest)?
                } else {
                    raw
                };
                let max = if key == "version" { 128 } else { 256 };
                if parsed.is_empty()
                    || parsed.len() > max
                    || parsed.contains('"')
                    || parsed.chars().any(char::is_control)
                    || fields.insert(key, parsed).is_some()
                {
                    return Err(AuthError::BadRequest);
                }
            }
            metadata.user_id = fields
                .get("userid")
                .map(|v| Uuid::parse_str(v).map_err(|_| AuthError::BadRequest))
                .transpose()?;
            metadata.client = fields.get("client").map(|v| (*v).to_owned());
            metadata.device = fields.get("device").map(|v| (*v).to_owned());
            metadata.device_id = fields.get("deviceid").map(|v| (*v).to_owned());
            metadata.version = fields.get("version").map(|v| (*v).to_owned());
            if let Some(token) = fields.get("token") {
                merge_token(&mut metadata.token, token)?;
            }
        } else {
            return Err(AuthError::BadRequest);
        }
    }
    for key in ["X-Emby-Token", "X-MediaBrowser-Token"] {
        if let Some(token) = one_header(headers, key)? {
            merge_token(&mut metadata.token, token)?;
        }
    }
    if let Some(token) = api_key {
        merge_token(&mut metadata.token, token)?;
    }
    Ok(metadata)
}

pub fn token_hash(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}

#[derive(sqlx::FromRow)]
pub struct Server {
    pub id: Uuid,
    pub name: String,
}

pub async fn server(pool: &PgPool) -> Result<Server, AuthError> {
    sqlx::query_as("SELECT id, name FROM servers WHERE singleton = TRUE")
        .fetch_optional(pool)
        .await
        .map_err(|_| AuthError::Unavailable)?
        .ok_or(AuthError::Unavailable)
}

pub async fn authenticate(
    pool: &PgPool,
    server_id: Uuid,
    metadata: &AuthMetadata,
) -> Result<AuthContext, AuthError> {
    let token = metadata.token.as_deref().ok_or(AuthError::Unauthorized)?;
    let row = sqlx::query_as::<_, AuthRow>(
        r#"SELECT t.id AS token_id, t.user_id, t.device_id, u.is_admin, d.device_id AS external_device_id
           FROM user_tokens t
           JOIN users u ON u.id = t.user_id AND u.server_id = t.server_id
           JOIN devices d ON d.id = t.device_id AND d.server_id = t.server_id
           WHERE t.server_id = $1 AND t.token_hash = $2 AND t.revoked_at IS NULL
             AND t.expires_at > CURRENT_TIMESTAMP AND NOT u.is_disabled"#,
    ).bind(server_id).bind(token_hash(token)).fetch_optional(pool).await
        .map_err(|_| AuthError::Unavailable)?.ok_or(AuthError::Unauthorized)?;
    if metadata.user_id.is_some_and(|id| id != row.user_id)
        || metadata
            .device_id
            .as_deref()
            .is_some_and(|id| id != row.external_device_id)
    {
        return Err(AuthError::Unauthorized);
    }
    Ok(AuthContext {
        server_id,
        user_id: row.user_id,
        token_id: row.token_id,
        device_id: row.device_id,
        is_admin: row.is_admin,
    })
}

#[derive(sqlx::FromRow)]
struct AuthRow {
    token_id: Uuid,
    user_id: Uuid,
    device_id: Uuid,
    is_admin: bool,
    external_device_id: String,
}

pub async fn public_users(pool: &PgPool, server_id: Uuid) -> Result<Vec<PublicUser>, AuthError> {
    // 不读取 password_hash；隐藏/禁用账号不会通过公开列表被枚举。
    sqlx::query_as("SELECT id, name, server_id, TRUE AS has_password FROM users WHERE server_id = $1 AND NOT is_disabled AND NOT is_hidden ORDER BY name, id LIMIT 100")
        .bind(server_id).fetch_all(pool).await.map_err(|_| AuthError::Unavailable)
}

fn valid_identity(name: &str, password: &str) -> bool {
    !name.trim().is_empty()
        && name.len() <= 200
        && !name.chars().any(char::is_control)
        && !password.is_empty()
        && password.len() <= 1024
}

pub async fn login(
    pool: &PgPool,
    server_id: Uuid,
    metadata: AuthMetadata,
    request: LoginRequest,
) -> Result<AuthenticationResult, AuthError> {
    if !valid_identity(&request.username, &request.password) {
        return Err(AuthError::BadRequest);
    }
    for (value, max) in [
        (&metadata.client, 256),
        (&metadata.device, 256),
        (&metadata.device_id, 256),
        (&metadata.version, 128),
    ] {
        if value
            .as_ref()
            .is_some_and(|v| v.is_empty() || v.len() > max || v.chars().any(char::is_control))
        {
            return Err(AuthError::BadRequest);
        }
    }
    let external_device_id = metadata.device_id.ok_or(AuthError::BadRequest)?;
    let client = metadata.client.unwrap_or_else(|| "Unknown".into());
    let version = metadata.version.unwrap_or_else(|| "Unknown".into());
    let device_name = metadata.device.unwrap_or_else(|| "Unknown".into());
    // 跨进程共享的全局预算也约束不存在的用户名：每服务器每分钟最多 30 次。
    let allowed = sqlx::query(
        r#"UPDATE servers SET login_attempts = CASE WHEN login_window <= CURRENT_TIMESTAMP - INTERVAL '1 minute' THEN 1 ELSE login_attempts + 1 END,
               login_window = CASE WHEN login_window <= CURRENT_TIMESTAMP - INTERVAL '1 minute' THEN CURRENT_TIMESTAMP ELSE login_window END
           WHERE id = $1 AND (login_attempts < 30 OR login_window <= CURRENT_TIMESTAMP - INTERVAL '1 minute')"#,
    ).bind(server_id).execute(pool).await.map_err(|_| AuthError::Unavailable)?;
    if allowed.rows_affected() == 0 {
        return Err(AuthError::RateLimited);
    }
    let mut tx = pool.begin().await.map_err(|_| AuthError::Unavailable)?;
    let row = sqlx::query_as::<_, LoginRow>(
        r#"SELECT id, name, password_hash, is_admin, is_disabled,
           (locked_until > CURRENT_TIMESTAMP) AS locked,
           (locked_until <= CURRENT_TIMESTAMP) AS expired_lock
           FROM users WHERE server_id = $1 AND lower(name) = lower($2) FOR UPDATE"#,
    )
    .bind(server_id)
    .bind(request.username.trim())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| AuthError::Unavailable)?
    .ok_or(AuthError::Unauthorized)?;
    if row.is_disabled || row.locked.unwrap_or(false) {
        return Err(AuthError::Unauthorized);
    }
    let _permit = PASSWORD_WORKERS
        .try_acquire()
        .map_err(|_| AuthError::RateLimited)?;
    let valid = tokio::task::spawn_blocking(move || {
        PasswordHash::new(&row.password_hash).is_ok_and(|hash| {
            Argon2::default()
                .verify_password(request.password.as_bytes(), &hash)
                .is_ok()
        })
    })
    .await
    .map_err(|_| AuthError::Unavailable)?;
    if !valid {
        sqlx::query(
            r#"UPDATE users SET failed_login_attempts = CASE WHEN $3 THEN 1 ELSE failed_login_attempts + 1 END,
               locked_until = CASE WHEN NOT $3 AND failed_login_attempts + 1 >= 5 THEN CURRENT_TIMESTAMP + INTERVAL '15 minutes' ELSE NULL END
               WHERE id = $1 AND server_id = $2"#,
        ).bind(row.id).bind(server_id).bind(row.expired_lock.unwrap_or(false)).execute(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
        tx.commit().await.map_err(|_| AuthError::Unavailable)?;
        return Err(AuthError::Unauthorized);
    }
    let device_id = sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO devices(id, server_id, device_id, client, device_name, version) VALUES ($1,$2,$3,$4,$5,$6)
           ON CONFLICT (server_id, device_id) DO UPDATE SET client = EXCLUDED.client, device_name = EXCLUDED.device_name, version = EXCLUDED.version RETURNING id"#,
    ).bind(Uuid::new_v4()).bind(server_id).bind(&external_device_id).bind(&client).bind(&device_name).bind(&version)
        .fetch_one(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
    let token = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let token_id = Uuid::new_v4();
    sqlx::query("INSERT INTO user_tokens(id,server_id,user_id,device_id,token_hash) VALUES ($1,$2,$3,$4,$5)")
        .bind(token_id).bind(server_id).bind(row.id).bind(device_id).bind(token_hash(&token))
        .execute(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
    let session_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO sessions(id,server_id,user_id,token_id,device_id) VALUES ($1,$2,$3,$4,$5)",
    )
    .bind(session_id)
    .bind(server_id)
    .bind(row.id)
    .bind(token_id)
    .bind(device_id)
    .execute(&mut *tx)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    sqlx::query(
        "UPDATE users SET failed_login_attempts=0, locked_until=NULL WHERE id=$1 AND server_id=$2",
    )
    .bind(row.id)
    .bind(server_id)
    .execute(&mut *tx)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(AuthenticationResult {
        access_token: token,
        server_id,
        user: UserSummary {
            id: row.id,
            name: row.name,
            server_id,
            policy: UserPolicy {
                is_administrator: row.is_admin,
                is_disabled: false,
            },
        },
        session_info: SessionInfo {
            id: session_id,
            user_id: row.id,
            device_id: external_device_id,
            client,
            device_name,
            application_version: version,
        },
    })
}

pub async fn logout(pool: &PgPool, context: &AuthContext) -> Result<(), AuthError> {
    let mut tx = pool.begin().await.map_err(|_| AuthError::Unavailable)?;
    let result = sqlx::query("UPDATE user_tokens SET revoked_at=CURRENT_TIMESTAMP WHERE id=$1 AND server_id=$2 AND user_id=$3 AND device_id=$4 AND revoked_at IS NULL")
        .bind(context.token_id).bind(context.server_id).bind(context.user_id).bind(context.device_id)
        .execute(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
    if result.rows_affected() != 1 {
        return Err(AuthError::Unauthorized);
    }
    sqlx::query("UPDATE sessions SET ended_at=CURRENT_TIMESTAMP WHERE server_id=$1 AND user_id=$2 AND token_id=$3 AND device_id=$4 AND ended_at IS NULL")
        .bind(context.server_id).bind(context.user_id).bind(context.token_id).bind(context.device_id)
        .execute(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(())
}

#[derive(sqlx::FromRow)]
struct LoginRow {
    id: Uuid,
    name: String,
    password_hash: String,
    is_admin: bool,
    is_disabled: bool,
    locked: Option<bool>,
    expired_lock: Option<bool>,
}

/// 仅用于受操作系统权限保护的本地 CLI。不会迁移，不会覆盖已有用户或重置管理员。
pub async fn create_local_user(
    pool: &PgPool,
    name: String,
    password: String,
    bootstrap_admin: bool,
) -> Result<Uuid, &'static str> {
    if !valid_identity(&name, &password) || password.len() < 12 {
        return Err("用户名无效或密码不在 12–1024 字节范围");
    }
    let password_hash = tokio::task::spawn_blocking(move || {
        let salt =
            SaltString::encode_b64(Uuid::new_v4().as_bytes()).map_err(|_| "无法创建密码盐")?;
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map(|hash| hash.to_string())
            .map_err(|_| "无法创建密码哈希")
    })
    .await
    .map_err(|_| "无法创建密码哈希")??;
    let mut tx = pool
        .begin()
        .await
        .map_err(|_| "身份数据库不可用，请先执行 --migrate")?;
    // 在服务器尚未存在时也串行化本地初始化；事务 advisory lock 自动释放。
    sqlx::query("SELECT pg_advisory_xact_lock(89445005)")
        .execute(&mut *tx)
        .await
        .map_err(|_| "初始化锁失败")?;
    sqlx::query(
        "INSERT INTO servers(id,name) VALUES ($1,'Yunova Media') ON CONFLICT(singleton) DO NOTHING",
    )
    .bind(Uuid::new_v4())
    .execute(&mut *tx)
    .await
    .map_err(|_| "初始化服务器失败")?;
    let server_id: Uuid = sqlx::query_scalar("SELECT id FROM servers WHERE singleton=TRUE")
        .fetch_one(&mut *tx)
        .await
        .map_err(|_| "读取服务器失败")?;
    let has_admin: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE server_id=$1 AND is_admin)")
            .bind(server_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| "读取管理员状态失败")?;
    if bootstrap_admin == has_admin {
        return Err(if has_admin {
            "管理员已初始化；本命令不重置密码"
        } else {
            "请先执行 --bootstrap-admin"
        });
    }
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO users(id,server_id,name,password_hash,is_admin) VALUES ($1,$2,$3,$4,$5)",
    )
    .bind(id)
    .bind(server_id)
    .bind(name.trim())
    .bind(password_hash)
    .bind(bootstrap_admin)
    .execute(&mut *tx)
    .await
    .map_err(|_| "创建用户失败（可能已存在）")?;
    tx.commit().await.map_err(|_| "创建用户事务失败")?;
    Ok(id)
}
