//! 自研本地媒体源与增量扫描 API；Emby 媒体路由仍需目标实例差分验证。
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path as AxumPath, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, aead::Aead};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{AuthContext, AuthError},
    worker::scan,
};

const MAX_ROOT_BYTES: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MediaError {
    BadRequest,
}

impl From<MediaError> for AuthError {
    fn from(error: MediaError) -> Self {
        match error {
            MediaError::BadRequest => AuthError::BadRequest,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct SourceRequest {
    root_path: String,
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "PascalCase")]
struct SourceSummary {
    id: Uuid,
    root_path: String,
    canonical_root: String,
    connection_id: Option<Uuid>,
    status: String,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "PascalCase")]
struct ItemSummary {
    id: Uuid,
    title: String,
    media_type: String,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    version_id: Uuid,
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "PascalCase")]
struct ItemInfo {
    id: Uuid,
    title: String,
    media_type: String,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    release_year: Option<i32>,
    community_rating: Option<f64>,
    hdr: bool,
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "PascalCase")]
struct VersionSummary {
    id: Uuid,
    item_id: Option<Uuid>,
    source_id: Uuid,
    relative_path: String,
    file_kind: String,
    size_bytes: i64,
    mtime_ns: i64,
    status: String,
    probe_status: String,
    is_reference: bool,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    release_year: Option<i32>,
    community_rating: Option<f64>,
    hdr: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct ScanAccepted {
    scan_id: Uuid,
    task_id: Uuid,
    status: &'static str,
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "PascalCase")]
struct ScanStatus {
    id: Uuid,
    source_id: Uuid,
    generation: i64,
    status: String,
    files_seen: i32,
    files_changed: i32,
    files_missing: i32,
    started_at: OffsetDateTime,
    finished_at: Option<OffsetDateTime>,
    task_status: Option<String>,
    attempts: Option<i32>,
    last_error: Option<String>,
}

#[derive(Deserialize, Default)]
struct ItemQuery {
    start_index: Option<i64>,
    limit: Option<i64>,
    search_term: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct ItemPage {
    items: Vec<ItemSummary>,
    total_record_count: i64,
    start_index: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct ItemDetail {
    item: ItemInfo,
    versions: Vec<VersionSummary>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct CollectionRequest {
    name: String,
    definition: serde_json::Value,
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "PascalCase")]
struct CollectionSummary {
    id: Uuid,
    name: String,
    definition: serde_json::Value,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ConnectionRequest {
    name: String,
    kind: String,
    endpoint: Option<String>,
    config: serde_json::Value,
    credential: Option<String>,
    oauth_state: Option<String>,
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "PascalCase")]
struct ConnectionSummary {
    id: Uuid,
    name: String,
    kind: String,
    endpoint: Option<String>,
    config: serde_json::Value,
    has_credential: bool,
    oauth_state: bool,
    drive_sync_cursor: Option<String>,
    status: String,
    last_error_code: Option<String>,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/media/sources", post(add_source).get(list_sources))
        .route("/api/v1/media/sources/{id}/scan", post(start_scan))
        .route("/api/v1/media/items", get(list_items))
        .route("/api/v1/media/items/{id}", get(get_item))
        .route(
            "/api/v1/media/collections",
            post(create_collection).get(list_collections),
        )
        .route(
            "/api/v1/media/collections/{id}",
            axum::routing::put(update_collection).delete(delete_collection),
        )
        .route(
            "/api/v1/media/collections/{id}/items",
            get(collection_items),
        )
        .route(
            "/api/v1/media/collections/{id}/export",
            get(export_collection),
        )
        .route(
            "/api/v1/media/connections",
            post(create_connection).get(list_connections),
        )
        .route(
            "/api/v1/media/connections/{id}",
            axum::routing::delete(delete_connection),
        )
        .route(
            "/api/v1/media/connections/{id}/mount",
            post(mount_connection),
        )
        .route(
            "/api/v1/media/connections/{id}/oauth/start",
            post(start_oauth),
        )
        .route(
            "/api/v1/media/connections/{id}/oauth/revoke",
            post(revoke_oauth),
        )
        .route(
            "/api/v1/media/sources/{source_id}/scan-status",
            get(scan_status),
        )
        .layer(DefaultBodyLimit::max(16 * 1024))
}

fn response(value: impl Serialize, status: StatusCode) -> Response {
    (status, [(header::CACHE_CONTROL, "no-store")], Json(value)).into_response()
}

fn canonical_root(input: &str) -> Result<PathBuf, MediaError> {
    if input.len() > MAX_ROOT_BYTES {
        return Err(MediaError::BadRequest);
    }
    let path = Path::new(input);
    if !path.is_absolute()
        || path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return Err(MediaError::BadRequest);
    }
    let metadata = fs::symlink_metadata(path).map_err(|_| MediaError::BadRequest)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(MediaError::BadRequest);
    }
    let canonical = fs::canonicalize(path).map_err(|_| MediaError::BadRequest)?;
    if canonical == Path::new("/") || !canonical.is_absolute() {
        return Err(MediaError::BadRequest);
    }
    Ok(canonical)
}

async fn add_source(
    State(state): State<AppState>,
    context: AuthContext,
    Json(body): Json<SourceRequest>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let canonical = canonical_root(&body.root_path)?;
    let source: SourceSummary = sqlx::query_as(
        r#"INSERT INTO media_sources(id,server_id,root_path,canonical_root)
           VALUES ($1,$2,$3,$4)
           ON CONFLICT (server_id,canonical_root) DO UPDATE SET root_path=EXCLUDED.root_path, status='online', updated_at=CURRENT_TIMESTAMP
           RETURNING id,root_path,canonical_root,connection_id,status,created_at,updated_at"#,
    )
    .bind(Uuid::new_v4()).bind(context.server_id).bind(&body.root_path)
    .bind(canonical.to_string_lossy().to_string()).fetch_one(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    Ok(response(source, StatusCode::OK))
}

async fn list_sources(
    State(state): State<AppState>,
    context: AuthContext,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let sources: Vec<SourceSummary> = sqlx::query_as("SELECT id,root_path,canonical_root,connection_id,status,created_at,updated_at FROM media_sources WHERE server_id=$1 ORDER BY created_at,id")
        .bind(context.server_id).fetch_all(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    Ok(response(sources, StatusCode::OK))
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ConnectionMountRequest {
    connection_id: Uuid,
    remote_path: Option<String>,
}

async fn mount_connection(
    State(state): State<AppState>,
    context: AuthContext,
    Json(body): Json<ConnectionMountRequest>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let path = body.remote_path.unwrap_or_default();
    if path.len() > 4096
        || path.chars().any(char::is_control)
        || path.split('/').any(|segment| segment == "..")
    {
        return Err(AuthError::BadRequest);
    }
    let remote: Option<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT kind,endpoint,credential_ciphertext FROM media_source_connections WHERE id=$1 AND server_id=$2",
    )
    .bind(body.connection_id)
    .bind(context.server_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let Some((kind, endpoint, credential_ciphertext)) = remote else {
        return Err(AuthError::Forbidden);
    };
    if kind != "webdav" {
        return Err(AuthError::BadRequest);
    }
    let endpoint = endpoint.ok_or(AuthError::BadRequest)?;
    let parsed_endpoint = reqwest::Url::parse(&endpoint).map_err(|_| AuthError::BadRequest)?;
    if !matches!(parsed_endpoint.scheme(), "http" | "https")
        || parsed_endpoint.username() != ""
        || parsed_endpoint.password().is_some()
    {
        return Err(AuthError::BadRequest);
    }
    if path.is_empty() {
        let credential = crate::cloud::decrypt_credential_value(credential_ciphertext.as_deref())?;
        let client = reqwest::Client::builder()
            .danger_accept_invalid_certs(false)
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .map_err(|_| AuthError::Unavailable)?;
        let mut request = client
            .request(
                reqwest::Method::from_bytes(b"PROPFIND").map_err(|_| AuthError::BadRequest)?,
                &endpoint,
            )
            .header("Depth", "0")
            .header("Content-Length", "0");
        if let Some(credential) = credential {
            request = request.header(
                "Authorization",
                format!("Basic {}", BASE64.encode(credential.as_bytes())),
            );
        }
        let probe = request
            .send()
            .await
            .map_err(|_| AuthError::Unavailable)?
            .status()
            .as_u16();
        if probe != 207 && !(200..300).contains(&probe) {
            return Err(AuthError::Unavailable);
        }
    }
    let canonical = format!("webdav://{}/{}", body.connection_id, path.trim_matches('/'));
    let root = if path.trim_matches('/').is_empty() {
        endpoint.trim_end_matches('/').to_owned()
    } else {
        format!(
            "{}/{}",
            endpoint.trim_end_matches('/'),
            path.trim_matches('/')
        )
    };
    let source: SourceSummary = sqlx::query_as(
        "INSERT INTO media_sources(id,server_id,root_path,canonical_root,connection_id,status) VALUES($1,$2,$3,$4,$5,'online') ON CONFLICT(server_id,canonical_root) DO UPDATE SET root_path=EXCLUDED.root_path,connection_id=EXCLUDED.connection_id,status='online',updated_at=clock_timestamp() RETURNING id,root_path,canonical_root,connection_id,status,created_at,updated_at",
    )
    .bind(Uuid::new_v4())
    .bind(context.server_id)
    .bind(root)
    .bind(canonical)
    .bind(body.connection_id)
    .fetch_one(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    Ok(response(source, StatusCode::CREATED))
}

async fn start_scan(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let (run_id, task_id) = scan::enqueue(&state.pool, context.server_id, id).await?;
    Ok(response(
        ScanAccepted {
            scan_id: run_id,
            task_id,
            status: "queued",
        },
        StatusCode::ACCEPTED,
    ))
}

async fn scan_status(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(source_id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let rows: Vec<ScanStatus> = sqlx::query_as(
        "SELECT r.id,r.source_id,r.generation,r.status,r.files_seen,r.files_changed,r.files_missing,r.started_at,r.finished_at,t.status AS task_status,t.attempts,t.last_error FROM scan_runs r JOIN media_sources s ON s.id=r.source_id LEFT JOIN task_queue t ON t.id=r.task_id WHERE r.source_id=$1 AND s.server_id=$2 ORDER BY r.generation DESC LIMIT 50",
    )
    .bind(source_id)
    .bind(context.server_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    Ok(response(rows, StatusCode::OK))
}

async fn list_items(
    State(state): State<AppState>,
    context: AuthContext,
    Query(query): Query<ItemQuery>,
) -> Result<Response, AuthError> {
    let start = query.start_index.unwrap_or(0).clamp(0, 10_000_000);
    let limit = query.limit.unwrap_or(50).clamp(1, 100);
    let term = query.search_term.unwrap_or_default();
    if term.len() > 256 || term.chars().any(char::is_control) {
        return Err(AuthError::BadRequest);
    }
    let pattern = if term.is_empty() {
        None
    } else {
        Some(format!("%{term}%"))
    };
    let total: i64 = sqlx::query_scalar("SELECT count(DISTINCT i.id) FROM media_items i JOIN media_versions v ON v.item_id=i.id JOIN media_sources s ON s.id=v.source_id WHERE i.server_id=$1 AND s.server_id=$1 AND v.status='available' AND v.file_kind='video' AND ($2::text IS NULL OR i.title ILIKE $2)")
        .bind(context.server_id).bind(&pattern).fetch_one(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    let items: Vec<ItemSummary> = sqlx::query_as("SELECT i.id,i.title,i.media_type,i.created_at,i.updated_at,v.id AS version_id FROM media_items i JOIN media_versions v ON v.item_id=i.id JOIN media_sources s ON s.id=v.source_id WHERE i.server_id=$1 AND s.server_id=$1 AND v.status='available' AND v.file_kind='video' AND ($2::text IS NULL OR i.title ILIKE $2) ORDER BY i.title,i.id LIMIT $3 OFFSET $4")
        .bind(context.server_id).bind(&pattern).bind(limit).bind(start).fetch_all(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    Ok(response(
        ItemPage {
            items,
            total_record_count: total,
            start_index: start,
        },
        StatusCode::OK,
    ))
}

fn validate_connection_credential(credential: Option<&str>) -> Result<(), AuthError> {
    if credential.is_some_and(|value| value.len() > 16384 || value.chars().any(char::is_control)) {
        return Err(AuthError::BadRequest);
    }
    Ok(())
}

fn encrypt_connection_credential(value: Option<&str>) -> Result<Option<String>, AuthError> {
    let Some(value) = value else { return Ok(None) };
    let encoded_key =
        std::env::var("YUNOVA_CLOUD_CREDENTIAL_KEY").map_err(|_| AuthError::Unavailable)?;
    let key: [u8; 32] = BASE64
        .decode(encoded_key)
        .map_err(|_| AuthError::Unavailable)?
        .try_into()
        .map_err(|_| AuthError::Unavailable)?;
    let cipher = XChaCha20Poly1305::new((&key).into());
    let nonce: [u8; 24] = std::array::from_fn(|_| rand::random());
    let mut output = nonce.to_vec();
    output.extend(
        cipher
            .encrypt((&nonce).into(), value.as_bytes())
            .map_err(|_| AuthError::Unavailable)?,
    );
    Ok(Some(BASE64.encode(output)))
}

fn valid_connection_kind(kind: &str) -> bool {
    matches!(kind, "webdav" | "google_drive" | "strm")
}

async fn create_connection(
    State(state): State<AppState>,
    context: AuthContext,
    Json(body): Json<ConnectionRequest>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    if body.name.trim().is_empty() || body.name.len() > 200 || !valid_connection_kind(&body.kind) {
        return Err(AuthError::BadRequest);
    }
    if body
        .endpoint
        .as_ref()
        .is_some_and(|value| value.len() > 4096 || value.chars().any(char::is_control))
    {
        return Err(AuthError::BadRequest);
    }
    validate_connection_credential(body.credential.as_deref())?;
    let encrypted_credential = encrypt_connection_credential(body.credential.as_deref())?;
    if body
        .oauth_state
        .as_ref()
        .is_some_and(|value| value.len() > 512 || value.chars().any(char::is_control))
    {
        return Err(AuthError::BadRequest);
    }
    let connection: ConnectionSummary = sqlx::query_as(
        "INSERT INTO media_source_connections(id,server_id,name,kind,endpoint,credential_ciphertext,config,oauth_state) VALUES($1,$2,$3,$4,$5,$6,$7,$8) RETURNING id,name,kind,endpoint,config,(credential_ciphertext IS NOT NULL) AS has_credential,(oauth_state IS NOT NULL) AS oauth_state,drive_sync_cursor,status,last_error_code,created_at,updated_at",
    )
    .bind(Uuid::new_v4())
    .bind(context.server_id)
    .bind(body.name.trim())
    .bind(body.kind)
    .bind(body.endpoint)
    .bind(encrypted_credential)
    .bind(body.config)
    .bind(body.oauth_state)
    .fetch_one(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    Ok(response(connection, StatusCode::CREATED))
}

async fn list_connections(
    State(state): State<AppState>,
    context: AuthContext,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let connections: Vec<ConnectionSummary> = sqlx::query_as(
        "SELECT id,name,kind,endpoint,config,(credential_ciphertext IS NOT NULL) AS has_credential,(oauth_state IS NOT NULL) AS oauth_state,drive_sync_cursor,status,last_error_code,created_at,updated_at FROM media_source_connections WHERE server_id=$1 ORDER BY name,id",
    )
    .bind(context.server_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    Ok(response(connections, StatusCode::OK))
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct OAuthStartResponse {
    connection_id: Uuid,
    authorization_url: String,
    state: String,
    expires_at: OffsetDateTime,
}

async fn start_oauth(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let connection: Option<(String, serde_json::Value)> = sqlx::query_as(
        "SELECT kind,config FROM media_source_connections WHERE id=$1 AND server_id=$2",
    )
    .bind(id)
    .bind(context.server_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let Some((kind, config)) = connection else {
        return Err(AuthError::Forbidden);
    };
    if kind != "google_drive" {
        return Err(AuthError::BadRequest);
    }
    let client_id = config
        .get("clientId")
        .and_then(serde_json::Value::as_str)
        .filter(|value| value.len() <= 512)
        .ok_or(AuthError::BadRequest)?;
    let redirect_uri = config
        .get("redirectUri")
        .and_then(serde_json::Value::as_str)
        .filter(|value| value.starts_with("https://") || value.starts_with("http://127.0.0.1"))
        .ok_or(AuthError::BadRequest)?;
    let state_value = Uuid::new_v4().to_string();
    let expires_at = OffsetDateTime::now_utc() + time::Duration::minutes(10);
    sqlx::query("UPDATE media_source_connections SET oauth_state=$3,oauth_expires_at=$4,status='configured',updated_at=clock_timestamp() WHERE id=$1 AND server_id=$2")
        .bind(id).bind(context.server_id).bind(&state_value).bind(expires_at).execute(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    let authorization_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fdrive.readonly&state={}&access_type=offline&prompt=consent",
        utf8_percent_encode(client_id, NON_ALPHANUMERIC),
        utf8_percent_encode(redirect_uri, NON_ALPHANUMERIC),
        utf8_percent_encode(&state_value, NON_ALPHANUMERIC)
    );
    Ok(response(
        OAuthStartResponse {
            connection_id: id,
            authorization_url,
            state: state_value,
            expires_at,
        },
        StatusCode::OK,
    ))
}

async fn revoke_oauth(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let result = sqlx::query("UPDATE media_source_connections SET credential_ciphertext=NULL,oauth_state=NULL,oauth_expires_at=NULL,status='configured',last_error_code=NULL,updated_at=clock_timestamp() WHERE id=$1 AND server_id=$2 AND kind='google_drive'")
        .bind(id).bind(context.server_id).execute(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    if result.rows_affected() != 1 {
        return Err(AuthError::Forbidden);
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn delete_connection(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let result = sqlx::query("DELETE FROM media_source_connections WHERE id=$1 AND server_id=$2")
        .bind(id)
        .bind(context.server_id)
        .execute(&state.pool)
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if result.rows_affected() != 1 {
        return Err(AuthError::Forbidden);
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn create_collection(
    State(state): State<AppState>,
    context: AuthContext,
    Json(body): Json<CollectionRequest>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    if body.name.trim().is_empty()
        || body.name.len() > 200
        || body.name.chars().any(char::is_control)
    {
        return Err(AuthError::BadRequest);
    }
    let collection: CollectionSummary = sqlx::query_as(
        "INSERT INTO media_collections(id,server_id,name,definition) VALUES($1,$2,$3,$4) RETURNING id,name,definition,created_at,updated_at",
    )
    .bind(Uuid::new_v4())
    .bind(context.server_id)
    .bind(body.name.trim())
    .bind(body.definition)
    .fetch_one(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    Ok(response(collection, StatusCode::CREATED))
}

async fn list_collections(
    State(state): State<AppState>,
    context: AuthContext,
) -> Result<Response, AuthError> {
    let collections: Vec<CollectionSummary> = sqlx::query_as(
        "SELECT id,name,definition,created_at,updated_at FROM media_collections WHERE server_id=$1 ORDER BY name,id",
    )
    .bind(context.server_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    Ok(response(collections, StatusCode::OK))
}

async fn update_collection(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
    Json(body): Json<CollectionRequest>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    if body.name.trim().is_empty()
        || body.name.len() > 200
        || body.name.chars().any(char::is_control)
    {
        return Err(AuthError::BadRequest);
    }
    let collection: CollectionSummary = sqlx::query_as(
        "UPDATE media_collections SET name=$3,definition=$4,updated_at=clock_timestamp() WHERE id=$1 AND server_id=$2 RETURNING id,name,definition,created_at,updated_at",
    )
    .bind(id)
    .bind(context.server_id)
    .bind(body.name.trim())
    .bind(body.definition)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?
    .ok_or(AuthError::Forbidden)?;
    Ok(response(collection, StatusCode::OK))
}

async fn delete_collection(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let result = sqlx::query("DELETE FROM media_collections WHERE id=$1 AND server_id=$2")
        .bind(id)
        .bind(context.server_id)
        .execute(&state.pool)
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if result.rows_affected() != 1 {
        return Err(AuthError::Forbidden);
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

fn definition_strings(definition: &serde_json::Value, key: &str) -> Option<Vec<String>> {
    let values = definition.get(key)?.as_array()?;
    let values: Vec<String> = values
        .iter()
        .filter_map(serde_json::Value::as_str)
        .filter(|value| !value.is_empty() && value.len() <= 128)
        .map(str::to_owned)
        .collect();
    (!values.is_empty()).then_some(values)
}

async fn collection_items(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
    Query(query): Query<ItemQuery>,
) -> Result<Response, AuthError> {
    let definition: serde_json::Value =
        sqlx::query_scalar("SELECT definition FROM media_collections WHERE id=$1 AND server_id=$2")
            .bind(id)
            .bind(context.server_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(|_| AuthError::Unavailable)?
            .ok_or(AuthError::Forbidden)?;
    let start = query.start_index.unwrap_or(0).clamp(0, 10_000_000);
    let limit = query.limit.unwrap_or(50).clamp(1, 100);
    let term = query.search_term.unwrap_or_default();
    if term.len() > 256 || term.chars().any(char::is_control) {
        return Err(AuthError::BadRequest);
    }
    let pattern = (!term.is_empty()).then(|| format!("%{term}%"));
    let min_year = definition
        .get("minYear")
        .and_then(serde_json::Value::as_i64)
        .filter(|value| (1800..=3000).contains(value));
    let max_year = definition
        .get("maxYear")
        .and_then(serde_json::Value::as_i64)
        .filter(|value| (1800..=3000).contains(value));
    let min_rating = definition
        .get("minRating")
        .and_then(serde_json::Value::as_f64)
        .filter(|value| (0.0..=10.0).contains(value));
    let unwatched_only = definition
        .get("unwatchedOnly")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let hdr = definition.get("hdr").and_then(serde_json::Value::as_bool);
    let excluded_term = definition
        .get("excludeTitle")
        .and_then(serde_json::Value::as_str)
        .map(|value| format!("%{value}%"));
    let countries = definition_strings(&definition, "countries");
    let languages = definition_strings(&definition, "languages");
    let genres = definition_strings(&definition, "genres");
    let total: i64 = sqlx::query_scalar(
        "SELECT count(DISTINCT i.id) FROM media_items i JOIN media_versions v ON v.item_id=i.id JOIN media_sources s ON s.id=v.source_id LEFT JOIN playback_progress p ON p.server_id=i.server_id AND p.user_id=$1 AND p.item_id=i.id WHERE i.server_id=$2 AND v.status='available' AND v.file_kind='video' AND ($3::text IS NULL OR i.title ILIKE $3) AND ($4::text IS NULL OR i.title NOT ILIKE $4) AND ($5::boolean=FALSE OR COALESCE(p.completed,FALSE)=FALSE) AND ($6::int IS NULL OR i.release_year >= $6) AND ($7::int IS NULL OR i.release_year <= $7) AND ($8::double precision IS NULL OR i.community_rating >= $8) AND ($9::boolean IS NULL OR i.hdr=$9) AND ($10::text[] IS NULL OR i.country_codes && $10) AND ($11::text[] IS NULL OR i.languages && $11) AND ($12::text[] IS NULL OR i.genres && $12)",
    )
    .bind(context.user_id)
    .bind(context.server_id)
    .bind(&pattern)
    .bind(&excluded_term)
    .bind(unwatched_only)
    .bind(min_year)
    .bind(max_year)
    .bind(min_rating)
    .bind(hdr)
    .bind(&countries)
    .bind(&languages)
    .bind(&genres)
    .fetch_one(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let items: Vec<ItemSummary> = sqlx::query_as(
        "SELECT i.id,i.title,i.media_type,i.created_at,i.updated_at,v.id AS version_id FROM media_items i JOIN media_versions v ON v.item_id=i.id JOIN media_sources s ON s.id=v.source_id LEFT JOIN playback_progress p ON p.server_id=i.server_id AND p.user_id=$1 AND p.item_id=i.id WHERE i.server_id=$2 AND v.status='available' AND v.file_kind='video' AND ($3::text IS NULL OR i.title ILIKE $3) AND ($4::text IS NULL OR i.title NOT ILIKE $4) AND ($5::boolean=FALSE OR COALESCE(p.completed,FALSE)=FALSE) AND ($6::int IS NULL OR i.release_year >= $6) AND ($7::int IS NULL OR i.release_year <= $7) AND ($8::double precision IS NULL OR i.community_rating >= $8) AND ($9::boolean IS NULL OR i.hdr=$9) AND ($10::text[] IS NULL OR i.country_codes && $10) AND ($11::text[] IS NULL OR i.languages && $11) AND ($12::text[] IS NULL OR i.genres && $12) ORDER BY i.title,i.id LIMIT $13 OFFSET $14",
    )
    .bind(context.user_id)
    .bind(context.server_id)
    .bind(&pattern)
    .bind(&excluded_term)
    .bind(unwatched_only)
    .bind(min_year)
    .bind(max_year)
    .bind(min_rating)
    .bind(hdr)
    .bind(&countries)
    .bind(&languages)
    .bind(&genres)
    .bind(limit)
    .bind(start)
    .fetch_all(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    Ok(response(
        ItemPage {
            items,
            total_record_count: total,
            start_index: start,
        },
        StatusCode::OK,
    ))
}

async fn export_collection(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
    Query(query): Query<ItemQuery>,
) -> Result<Response, AuthError> {
    collection_items(State(state), context, AxumPath(id), Query(query)).await
}

async fn get_item(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    let item: ItemInfo = sqlx::query_as("SELECT id,title,media_type,created_at,updated_at,release_year,community_rating,hdr FROM media_items WHERE id=$1 AND server_id=$2")
        .bind(id).bind(context.server_id).fetch_optional(&state.pool).await.map_err(|_| AuthError::Unavailable)?.ok_or(AuthError::Forbidden)?;
    let versions: Vec<VersionSummary> = sqlx::query_as("SELECT v.id,v.item_id,v.source_id,v.relative_path,v.file_kind,v.size_bytes,v.mtime_ns,v.status,v.probe_status,(v.reference_uri IS NOT NULL) AS is_reference,v.created_at,v.updated_at FROM media_versions v JOIN media_sources s ON s.id=v.source_id WHERE v.item_id=$1 AND s.server_id=$2 ORDER BY v.status,v.id")
        .bind(id).bind(context.server_id).fetch_all(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    Ok(response(ItemDetail { item, versions }, StatusCode::OK))
}
