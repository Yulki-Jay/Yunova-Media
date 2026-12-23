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
use serde_json::json;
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
    normalized_title: Option<String>,
    metadata_locked: bool,
    genres: Vec<String>,
    actor_names: Vec<String>,
    tmdb_id: Option<i64>,
    original_title: Option<String>,
    overview: Option<String>,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
    poster_url: Option<String>,
    backdrop_url: Option<String>,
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
    normalized_title: Option<String>,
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
        .route(
            "/api/v1/media/items/{id}",
            get(get_item).put(update_item_metadata),
        )
        .route(
            "/api/v1/media/items/{id}/metadata/refresh",
            post(refresh_item_metadata),
        )
        .route("/api/v1/media/items/{id}/merge", post(merge_items))
        .route("/Items/{Id}", get(emby_get_item))
        .route("/Users/{UserId}/Items/Latest", get(emby_user_latest_items))
        .route("/Users/{UserId}/Items/Resume", get(emby_user_resume_items))
        .route("/Users/{UserId}/Items", get(emby_user_list_items))
        .route("/Users/{UserId}/Items/{Id}", get(emby_user_item))
        .route("/Items", get(emby_list_items))
        .route("/Items/Filters", get(emby_item_filters_legacy))
        .route("/Items/Filters2", get(emby_item_filters))
        .route("/Items/Counts", get(emby_item_counts))
        .route(
            "/Users/{UserId}/FavoriteItems/{Id}",
            post(emby_mark_favorite).delete(emby_unmark_favorite),
        )
        .route("/Items/{Id}/Images/{Type}/{Index}", get(emby_item_artwork))
        .route(
            "/api/v1/media/items/{id}/artwork/{kind}",
            get(get_item_artwork),
        )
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
            "/api/v1/media/oauth/google/callback",
            get(complete_google_oauth),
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

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct EmbyItemsQuery {
    user_id: Option<Uuid>,
    parent_id: Option<Uuid>,
    search_term: Option<String>,
    include_item_types: Option<String>,
    start_index: Option<i64>,
    limit: Option<i64>,
    recursive: Option<bool>,
    exclude_item_types: Option<String>,
    media_types: Option<String>,
    ids: Option<String>,
    is_favorite: Option<bool>,
    min_resume_pct: Option<i32>,
    max_resume_pct: Option<i32>,
    is_played: Option<bool>,
    years: Option<String>,
    genres: Option<String>,
    enable_user_data: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
struct EmbyLatestItemsQuery {
    limit: Option<i64>,
    parent_id: Option<String>,
    include_item_types: Option<String>,
    exclude_item_types: Option<String>,
    is_played: Option<bool>,
    enable_user_data: Option<bool>,
}

fn check_emby_user(context: &AuthContext, requested: Option<Uuid>) -> Result<(), AuthError> {
    if requested.is_some_and(|user_id| user_id != context.user_id) {
        return Err(AuthError::Forbidden);
    }
    Ok(())
}

fn parse_emby_uuid_list(value: &str) -> Result<Vec<Uuid>, AuthError> {
    if value.is_empty() || value.len() > 8192 || value.chars().any(char::is_control) {
        return Err(AuthError::BadRequest);
    }
    let items = value
        .split(',')
        .map(|part| Uuid::parse_str(part.trim()).map_err(|_| AuthError::BadRequest))
        .collect::<Result<Vec<_>, _>>()?;
    if items.is_empty() || items.len() > 100 {
        return Err(AuthError::BadRequest);
    }
    Ok(items)
}

fn parse_emby_csv(value: &str) -> Result<Vec<String>, AuthError> {
    if value.is_empty() || value.len() > 2048 || value.chars().any(char::is_control) {
        return Err(AuthError::BadRequest);
    }
    let values: Vec<String> = value.split(',').map(str::trim).map(str::to_owned).collect();
    if values.is_empty()
        || values.len() > 32
        || values
            .iter()
            .any(|part| part.is_empty() || part.len() > 128)
    {
        return Err(AuthError::BadRequest);
    }
    Ok(values)
}

fn parse_emby_years(value: &str) -> Result<Vec<i32>, AuthError> {
    if value.is_empty() || value.len() > 1024 || value.chars().any(char::is_control) {
        return Err(AuthError::BadRequest);
    }
    value
        .split(',')
        .map(|part| {
            part.trim()
                .parse::<i32>()
                .map_err(|_| AuthError::BadRequest)
        })
        .collect()
}

async fn emby_filtered_count(
    pool: &sqlx::PgPool,
    server_id: Uuid,
    user_id: Uuid,
    pattern: &Option<String>,
    include_types: &Option<Vec<String>>,
    exclude_types: &Option<Vec<String>>,
    ids: &Option<Vec<Uuid>>,
    favorite: Option<bool>,
    played: Option<bool>,
    years: &Option<Vec<i32>>,
) -> Result<(i64, i64), AuthError> {
    sqlx::query_as(
        "SELECT count(DISTINCT i.id),count(DISTINCT CASE WHEN NOT COALESCE(u.played,FALSE) THEN i.id END) FROM media_items i JOIN media_versions v ON v.item_id=i.id JOIN media_sources s ON s.id=v.source_id LEFT JOIN user_item_data u ON u.server_id=i.server_id AND u.user_id=$2 AND u.item_id=i.id LEFT JOIN user_favorites fav ON fav.server_id=i.server_id AND fav.user_id=$2 AND fav.item_id=i.id WHERE i.server_id=$1 AND s.status='online' AND v.status='available' AND v.file_kind='video' AND ($3::text IS NULL OR i.title ILIKE $3) AND ($4::text[] IS NULL OR i.media_type=ANY($4)) AND ($5::text[] IS NULL OR NOT i.media_type=ANY($5)) AND ($6::uuid[] IS NULL OR i.id=ANY($6)) AND ($7::boolean IS NULL OR COALESCE(fav.item_id IS NOT NULL,FALSE)=$7) AND ($8::boolean IS NULL OR COALESCE(u.played,FALSE)=$8) AND ($9::int[] IS NULL OR i.release_year=ANY($9))",
    )
    .bind(server_id)
    .bind(user_id)
    .bind(pattern)
    .bind(include_types)
    .bind(exclude_types)
    .bind(ids)
    .bind(favorite)
    .bind(played)
    .bind(years)
    .fetch_one(pool)
    .await
    .map_err(|_| AuthError::Unavailable)
}

async fn emby_filtered_items(
    pool: &sqlx::PgPool,
    server_id: Uuid,
    user_id: Uuid,
    pattern: &Option<String>,
    include_types: &Option<Vec<String>>,
    exclude_types: &Option<Vec<String>>,
    ids: &Option<Vec<Uuid>>,
    favorite: Option<bool>,
    played: Option<bool>,
    years: &Option<Vec<i32>>,
    limit: i64,
    start: i64,
) -> Result<
    Vec<(
        Uuid,
        String,
        String,
        Option<i32>,
        Option<f64>,
        Option<String>,
        Vec<String>,
        Vec<String>,
        bool,
        bool,
    )>,
    AuthError,
> {
    sqlx::query_as(
        "SELECT DISTINCT ON (i.id) i.id,i.title,i.media_type,i.release_year,i.community_rating,i.overview,i.genres,i.actor_names,COALESCE(fav.item_id IS NOT NULL,FALSE),COALESCE(u.played,FALSE) FROM media_items i JOIN media_versions v ON v.item_id=i.id JOIN media_sources s ON s.id=v.source_id LEFT JOIN user_item_data u ON u.server_id=i.server_id AND u.user_id=$2 AND u.item_id=i.id LEFT JOIN user_favorites fav ON fav.server_id=i.server_id AND fav.user_id=$2 AND fav.item_id=i.id WHERE i.server_id=$1 AND s.status='online' AND v.status='available' AND v.file_kind='video' AND ($3::text IS NULL OR i.title ILIKE $3) AND ($4::text[] IS NULL OR i.media_type=ANY($4)) AND ($5::text[] IS NULL OR NOT i.media_type=ANY($5)) AND ($6::uuid[] IS NULL OR i.id=ANY($6)) AND ($7::boolean IS NULL OR COALESCE(fav.item_id IS NOT NULL,FALSE)=$7) AND ($8::boolean IS NULL OR COALESCE(u.played,FALSE)=$8) AND ($9::int[] IS NULL OR i.release_year=ANY($9)) ORDER BY i.id,v.id LIMIT $10 OFFSET $11",
    )
    .bind(server_id)
    .bind(user_id)
    .bind(pattern)
    .bind(include_types)
    .bind(exclude_types)
    .bind(ids)
    .bind(favorite)
    .bind(played)
    .bind(years)
    .bind(limit)
    .bind(start)
    .fetch_all(pool)
    .await
    .map_err(|_| AuthError::Unavailable)
}

async fn emby_user_list_items(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(user_id): AxumPath<Uuid>,
    Query(query): Query<EmbyItemsQuery>,
) -> Result<Response, AuthError> {
    context.require_user(user_id)?;
    emby_list_items(State(state), context, Query(query)).await
}

async fn emby_user_latest_items(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(user_id): AxumPath<Uuid>,
    Query(query): Query<EmbyLatestItemsQuery>,
) -> Result<Response, AuthError> {
    context.require_user(user_id)?;
    let limit = query.limit.unwrap_or(20).clamp(1, 100);
    if query
        .parent_id
        .as_deref()
        .is_some_and(|parent_id| !parent_id.is_empty())
    {
        // Folder hierarchy is not present in the current media model.
        return Ok(response(json!([]), StatusCode::OK));
    }
    let include_types = query
        .include_item_types
        .as_deref()
        .map(parse_emby_csv)
        .transpose()?;
    let exclude_types = query
        .exclude_item_types
        .as_deref()
        .map(parse_emby_csv)
        .transpose()?;
    let rows: Vec<(
        Uuid,
        String,
        Option<i32>,
        Option<f64>,
        Option<String>,
        Vec<String>,
        Vec<String>,
        time::OffsetDateTime,
        bool,
        i32,
        Option<time::OffsetDateTime>,
        i64,
        i64,
        bool,
    )> = sqlx::query_as(
        r#"WITH latest AS (
               SELECT DISTINCT ON (i.id)
                      i.id,i.title,i.release_year,i.community_rating,i.overview,
                      i.genres,i.actor_names,i.created_at,
                      COALESCE(d.played,FALSE) AS played,
                      COALESCE(d.play_count,0) AS play_count,
                      d.last_played_at,
                      COALESCE(p.position_ms,0) AS position_ms,
                      COALESCE(p.duration_ms,0) AS duration_ms,
                      EXISTS(SELECT 1 FROM user_favorites f
                             WHERE f.server_id=i.server_id AND f.user_id=$2 AND f.item_id=i.id) AS is_favorite
               FROM media_items i
               JOIN media_versions v ON v.item_id=i.id
               JOIN media_sources s ON s.id=v.source_id AND s.server_id=i.server_id
               LEFT JOIN user_item_data d ON d.server_id=i.server_id AND d.user_id=$2 AND d.item_id=i.id
               LEFT JOIN playback_progress p ON p.server_id=i.server_id AND p.user_id=$2 AND p.item_id=i.id
               WHERE i.server_id=$1 AND s.status='online' AND v.status='available' AND v.file_kind='video'
                 AND ($3::text[] IS NULL OR i.media_type=ANY($3))
                 AND ($4::text[] IS NULL OR NOT i.media_type=ANY($4))
                 AND ($5::boolean IS NULL OR COALESCE(d.played,FALSE)=$5)
               ORDER BY i.id,v.updated_at DESC,v.id
           )
           SELECT id,title,release_year,community_rating,overview,genres,actor_names,created_at,
                  played,play_count,last_played_at,position_ms,duration_ms,is_favorite
           FROM latest
           ORDER BY created_at DESC,id DESC
           LIMIT $6"#,
    )
    .bind(context.server_id)
    .bind(user_id)
    .bind(&include_types)
    .bind(&exclude_types)
    .bind(query.is_played)
    .bind(limit)
    .fetch_all(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let include_user_data = query.enable_user_data.unwrap_or(true);
    let items = rows
        .into_iter()
        .map(|(id, name, year, rating, overview, genres, actors, created_at, played, play_count, last_played_at, position_ms, duration_ms, is_favorite)| {
            let mut item = serde_json::Map::from_iter([
                ("Id".into(), json!(id)),
                ("Name".into(), json!(name)),
                ("Type".into(), json!("Movie")),
                ("ServerId".into(), json!(context.server_id)),
                ("DateCreated".into(), json!(created_at)),
                ("ProductionYear".into(), json!(year)),
                ("CommunityRating".into(), json!(rating)),
                ("Overview".into(), json!(overview)),
                ("Genres".into(), json!(genres)),
                ("People".into(), json!(actors.into_iter().map(|name| json!({"Name":name,"Type":"Actor"})).collect::<Vec<_>>())),
            ]);
            if include_user_data {
                let last_played_date = last_played_at.map(|value| {
                    value.format(&time::format_description::well_known::Rfc3339).unwrap_or_default()
                });
                item.insert("UserData".into(), json!({
                    "ItemId":id,
                    "Key":id.to_string(),
                    "IsFavorite":is_favorite,
                    "Played":played,
                    "PlayCount":play_count,
                    "LastPlayedDate":last_played_date,
                    "PlaybackPositionTicks":position_ms as i128 * 10_000,
                    "PlayedPercentage":(duration_ms>0).then_some(position_ms as f64/duration_ms as f64*100.0),
                }));
            }
            serde_json::Value::Object(item)
        })
        .collect::<Vec<_>>();
    Ok(response(serde_json::Value::Array(items), StatusCode::OK))
}

async fn emby_user_resume_items(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(user_id): AxumPath<Uuid>,
    Query(query): Query<EmbyItemsQuery>,
) -> Result<Response, AuthError> {
    context.require_user(user_id)?;
    let start = query.start_index.unwrap_or(0).clamp(0, 10_000_000);
    let limit = query.limit.unwrap_or(50).clamp(1, 100);
    if query.parent_id.is_some() || query.recursive == Some(false) {
        return Ok(response(
            json!({"Items": [], "TotalRecordCount": 0, "StartIndex": start}),
            StatusCode::OK,
        ));
    }
    let include_types = query
        .include_item_types
        .as_deref()
        .map(parse_emby_csv)
        .transpose()?;
    let exclude_types = query
        .exclude_item_types
        .as_deref()
        .map(parse_emby_csv)
        .transpose()?;
    let ids = query.ids.as_deref().map(parse_emby_uuid_list).transpose()?;
    if ids.as_ref().is_some_and(|ids| ids.is_empty()) {
        return Err(AuthError::BadRequest);
    }
    let min_resume_pct = query.min_resume_pct.unwrap_or(0);
    let max_resume_pct = query.max_resume_pct.unwrap_or(100);
    if !(0..=100).contains(&min_resume_pct)
        || !(0..=100).contains(&max_resume_pct)
        || min_resume_pct > max_resume_pct
    {
        return Err(AuthError::BadRequest);
    }
    let rows: Vec<(
        Uuid,
        String,
        Option<i32>,
        Option<f64>,
        Option<String>,
        Vec<String>,
        Vec<String>,
        bool,
        i64,
        i64,
        i64,
    )> = sqlx::query_as(
        r#"WITH resumed AS (
               SELECT i.id,i.title,i.release_year,i.community_rating,i.overview,i.genres,i.actor_names,
                      COALESCE(d.played,FALSE) AS played,
                      COALESCE(p.position_ms,0) AS position_ms,
                      COALESCE(p.duration_ms,0) AS duration_ms,
                      COUNT(*) OVER () AS total,
                      ROW_NUMBER() OVER (ORDER BY p.position_ms DESC,i.title,i.id) AS row_number
               FROM media_items i
               JOIN playback_progress p ON p.server_id=i.server_id AND p.user_id=$2 AND p.item_id=i.id
               JOIN media_versions v ON v.item_id=i.id
               JOIN media_sources s ON s.id=v.source_id AND s.server_id=i.server_id
               LEFT JOIN user_item_data d ON d.server_id=i.server_id AND d.user_id=$2 AND d.item_id=i.id
               LEFT JOIN user_favorites f ON f.server_id=i.server_id AND f.user_id=$2 AND f.item_id=i.id
               WHERE i.server_id=$1 AND s.status='online' AND v.status='available' AND v.file_kind='video'
                 AND p.position_ms>0 AND NOT p.completed
                 AND (p.duration_ms=0 OR p.position_ms<p.duration_ms)
                 AND (p.duration_ms=0 OR p.position_ms::DOUBLE PRECISION/p.duration_ms::DOUBLE PRECISION*100.0 BETWEEN $8::double precision AND $9::double precision)
                 AND ($3::text[] IS NULL OR i.media_type=ANY($3))
                 AND ($4::text[] IS NULL OR NOT i.media_type=ANY($4))
                 AND ($5::uuid[] IS NULL OR i.id=ANY($5))
                 AND ($6::boolean IS NULL OR COALESCE(f.item_id IS NOT NULL,FALSE)=$6)
                 AND (NOT $7 OR COALESCE(d.played,FALSE)=FALSE)
           )
           SELECT id,title,release_year,community_rating,overview,genres,actor_names,played,position_ms,duration_ms,total
           FROM resumed
           WHERE row_number>$10 AND row_number<=$10+$11
           ORDER BY row_number"#,
    )
    .bind(context.server_id)
    .bind(user_id)
    .bind(&include_types)
    .bind(&exclude_types)
    .bind(&ids)
    .bind(query.is_favorite)
    .bind(query.is_played.unwrap_or(false))
    .bind(min_resume_pct)
    .bind(max_resume_pct)
    .bind(start)
    .bind(limit)
    .fetch_all(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let total = rows.first().map_or(0, |row| row.10);
    let items = rows
        .into_iter()
        .map(|(id, name, year, rating, overview, genres, actors, played, position_ms, duration_ms, _)| {
            json!({
                "Id": id,
                "Name": name,
                "Type": "Movie",
                "ProductionYear": year,
                "CommunityRating": rating,
                "Overview": overview,
                "Genres": genres,
                "People": actors.into_iter().map(|name| json!({"Name": name, "Type": "Actor"})).collect::<Vec<_>>(),
                "UserData": {
                    "ItemId": id,
                    "Key": id.to_string(),
                    "IsFavorite": query.is_favorite.unwrap_or(false),
                    "Played": played,
                    "PlaybackPositionTicks": position_ms as i128 * 10_000,
                    "PlayedPercentage": (duration_ms > 0).then_some(position_ms as f64 / duration_ms as f64 * 100.0),
                }
            })
        })
        .collect::<Vec<_>>();
    Ok(response(
        json!({"Items": items, "TotalRecordCount": total, "StartIndex": start}),
        StatusCode::OK,
    ))
}

async fn emby_list_items(
    State(state): State<AppState>,
    context: AuthContext,
    Query(query): Query<EmbyItemsQuery>,
) -> Result<Response, AuthError> {
    check_emby_user(&context, query.user_id)?;
    let start = query.start_index.unwrap_or(0).clamp(0, 10_000_000);
    let limit = query.limit.unwrap_or(50).clamp(1, 100);
    if query.parent_id.is_some() || query.recursive == Some(false) {
        return Ok(response(
            json!({"Items":[],"TotalRecordCount":0,"StartIndex":start}),
            StatusCode::OK,
        ));
    }
    let pattern = if let Some(term) = query.search_term.as_deref() {
        if term.len() > 256 || term.chars().any(char::is_control) {
            return Err(AuthError::BadRequest);
        }
        Some(format!("%{term}%"))
    } else {
        None
    };
    let include_types = query
        .include_item_types
        .as_deref()
        .map(parse_emby_csv)
        .transpose()?;
    let exclude_types = query
        .exclude_item_types
        .as_deref()
        .map(parse_emby_csv)
        .transpose()?;
    let ids = query.ids.as_deref().map(parse_emby_uuid_list).transpose()?;
    let favorite = query.is_favorite;
    let played = query.is_played;
    let country_years = query.years.as_deref().map(parse_emby_years).transpose()?;
    let (total, _): (i64, i64) = emby_filtered_count(
        &state.pool,
        context.server_id,
        context.user_id,
        &pattern,
        &include_types,
        &exclude_types,
        &ids,
        favorite,
        played,
        &country_years,
    )
    .await?;
    let rows: Vec<(
        Uuid,
        String,
        String,
        Option<i32>,
        Option<f64>,
        Option<String>,
        Vec<String>,
        Vec<String>,
        bool,
        bool,
    )> = emby_filtered_items(
        &state.pool,
        context.server_id,
        context.user_id,
        &pattern,
        &include_types,
        &exclude_types,
        &ids,
        favorite,
        played,
        &country_years,
        limit,
        start,
    )
    .await?;
    let items: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|(id, name, _media_type, year, rating, overview, genres, actors, is_favorite, is_played)| {
            json!({
                "Id":id,
                "Name":name,
                "Type":"Movie",
                "ProductionYear":year,
                "CommunityRating":rating,
                "Overview":overview,
                "Genres":genres,
                "UserData":{"IsFavorite":is_favorite,"Played":is_played},
                "People":actors.into_iter().map(|name|json!({"Name":name,"Type":"Actor"})).collect::<Vec<_>>()
            })
        })
        .collect();
    Ok(response(
        json!({"Items":items,"TotalRecordCount":total,"StartIndex":start}),
        StatusCode::OK,
    ))
}

async fn emby_item_filters_legacy(
    State(state): State<AppState>,
    context: AuthContext,
    Query(query): Query<EmbyItemsQuery>,
) -> Result<Response, AuthError> {
    let base = item_filter_base(&context, &query)?;
    if base.parent_id.is_some() {
        return Ok(response(
            json!({"Genres": [], "Tags": [], "OfficialRatings": [], "Years": []}),
            StatusCode::OK,
        ));
    }
    let (genres, tags, years) =
        collect_item_facets(&state, &base, query.enable_user_data.unwrap_or(false)).await?;
    Ok(response(
        json!({"Genres": genres, "Tags": tags, "OfficialRatings": [], "Years": years}),
        StatusCode::OK,
    ))
}

async fn emby_item_filters(
    State(state): State<AppState>,
    context: AuthContext,
    Query(query): Query<EmbyItemsQuery>,
) -> Result<Response, AuthError> {
    let base = item_filter_base(&context, &query)?;
    if base.parent_id.is_some() {
        return Ok(response(
            json!({"Genres": [], "Studios": [], "Tags": []}),
            StatusCode::OK,
        ));
    }
    let (genres, tags, _) =
        collect_item_facets(&state, &base, query.enable_user_data.unwrap_or(false)).await?;
    let genre_facets: Vec<serde_json::Value> = genres
        .into_iter()
        .map(|name| serde_json::json!({"Name": name, "Id": stable_facet_id(&name)}))
        .collect();
    Ok(response(
        json!({"Genres": genre_facets, "Studios": [], "Tags": tags}),
        StatusCode::OK,
    ))
}

#[derive(Debug, Clone)]
struct ItemFilterBase {
    user_id: Uuid,
    parent_id: Option<Uuid>,
    include_types: Option<Vec<String>>,
    exclude_types: Option<Vec<String>>,
    genres: Option<Vec<String>>,
    years: Option<Vec<i32>>,
    favorite: Option<bool>,
    played: Option<bool>,
}

fn item_filter_base(
    context: &AuthContext,
    query: &EmbyItemsQuery,
) -> Result<ItemFilterBase, AuthError> {
    check_emby_user(context, query.user_id)?;
    let include_types = query
        .include_item_types
        .as_deref()
        .map(parse_emby_csv)
        .transpose()?;
    let exclude_types = query
        .exclude_item_types
        .as_deref()
        .map(parse_emby_csv)
        .transpose()?;
    if let Some(media_types) = query.media_types.as_deref() {
        parse_emby_csv(media_types)?;
    }

    let genres = query
        .genres
        .as_deref()
        .map(parse_emby_pipe_csv)
        .transpose()?;
    let years = query.years.as_deref().map(parse_emby_years).transpose()?;
    let parent_id = query.parent_id;
    Ok(ItemFilterBase {
        user_id: context.user_id,
        parent_id,
        include_types,
        exclude_types,
        genres,
        years,
        favorite: query.is_favorite,
        played: query.is_played,
    })
}

fn stable_facet_id(name: &str) -> i64 {
    let mut hash = 2_166_136_261_u32;
    for byte in name.to_lowercase().bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    i64::from(hash)
}

fn parse_emby_pipe_csv(value: &str) -> Result<Vec<String>, AuthError> {
    if value.is_empty() || value.len() > 2048 || value.chars().any(char::is_control) {
        return Err(AuthError::BadRequest);
    }
    let values: Vec<String> = value.split('|').map(str::trim).map(str::to_owned).collect();
    if values.is_empty()
        || values.len() > 32
        || values.iter().any(|v| v.is_empty() || v.len() > 128)
    {
        return Err(AuthError::BadRequest);
    }
    Ok(values)
}

async fn collect_item_facets(
    state: &AppState,
    base: &ItemFilterBase,
    _include_user_data: bool,
) -> Result<(Vec<String>, Vec<String>, Vec<i32>), AuthError> {
    let genre_names: Vec<String> = sqlx::query_scalar(
        r#"SELECT DISTINCT genre.name AS name
           FROM media_items i
           JOIN media_versions v ON v.item_id=i.id
           JOIN media_sources s ON s.id=v.source_id AND s.server_id=i.server_id
           CROSS JOIN LATERAL unnest(i.genres) AS genre(name)
           LEFT JOIN user_item_data d ON d.server_id=i.server_id AND d.user_id=$2 AND d.item_id=i.id
           LEFT JOIN user_favorites f ON f.server_id=i.server_id AND f.user_id=$2 AND f.item_id=i.id
           WHERE i.server_id=$1 AND s.status='online' AND v.status='available' AND v.file_kind='video'
             AND ($3::text[] IS NULL OR i.media_type=ANY($3))
             AND ($4::text[] IS NULL OR NOT i.media_type=ANY($4))
             AND (cardinality($5::text[])=0 OR genre.name=ANY($5))
             AND ($6::int[] IS NULL OR i.release_year=ANY($6))
             AND ($7::boolean IS NULL OR COALESCE(f.item_id IS NOT NULL,FALSE)=$7)
             AND ($8::boolean IS NULL OR COALESCE(d.played,FALSE)=$8)
           ORDER BY genre.name"#,
    )
    .bind(base.user_id)
    .bind(&base.include_types)
    .bind(&base.exclude_types)
    .bind(base.genres.as_ref().filter(|values| !values.is_empty()))
    .bind(&base.years)
    .bind(base.favorite)
    .bind(base.played)
    .fetch_all(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let tags: Vec<String> = sqlx::query_scalar(
        r#"SELECT DISTINCT tag.name AS name
           FROM media_items i
           JOIN media_versions v ON v.item_id=i.id
           JOIN media_sources s ON s.id=v.source_id AND s.server_id=i.server_id
           CROSS JOIN LATERAL unnest(i.actor_names) AS tag(name)
           LEFT JOIN user_item_data d ON d.server_id=i.server_id AND d.user_id=$2 AND d.item_id=i.id
           LEFT JOIN user_favorites f ON f.server_id=i.server_id AND f.user_id=$2 AND f.item_id=i.id
           WHERE i.server_id=$1 AND s.status='online' AND v.status='available' AND v.file_kind='video'
             AND ($3::text[] IS NULL OR i.media_type=ANY($3))
             AND ($4::text[] IS NULL OR NOT i.media_type=ANY($4))
             AND ($5::text[] IS NULL OR i.genres && $5)
             AND ($6::int[] IS NULL OR i.release_year=ANY($6))
             AND ($7::boolean IS NULL OR COALESCE(f.item_id IS NOT NULL,FALSE)=$7)
             AND ($8::boolean IS NULL OR COALESCE(d.played,FALSE)=$8)
           ORDER BY tag.name"#,
    )
    .bind(base.user_id)
    .bind(&base.include_types)
    .bind(&base.exclude_types)
    .bind(&base.genres)
    .bind(&base.years)
    .bind(base.favorite)
    .bind(base.played)
    .fetch_all(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let year_rows: Vec<i32> = sqlx::query_scalar(
        r#"SELECT DISTINCT i.release_year
           FROM media_items i
           JOIN media_versions v ON v.item_id=i.id
           JOIN media_sources s ON s.id=v.source_id AND s.server_id=i.server_id
           LEFT JOIN user_item_data d ON d.server_id=i.server_id AND d.user_id=$2 AND d.item_id=i.id
           LEFT JOIN user_favorites f ON f.server_id=i.server_id AND f.user_id=$2 AND f.item_id=i.id
           WHERE i.server_id=$1 AND s.status='online' AND v.status='available' AND v.file_kind='video'
             AND i.release_year IS NOT NULL
             AND ($3::text[] IS NULL OR i.media_type=ANY($3))
             AND ($4::text[] IS NULL OR NOT i.media_type=ANY($4))
             AND ($5::text[] IS NULL OR i.genres && $5)
             AND ($6::boolean IS NULL OR COALESCE(f.item_id IS NOT NULL,FALSE)=$6)
             AND ($7::boolean IS NULL OR COALESCE(d.played,FALSE)=$7)
           ORDER BY i.release_year"#,
    )
    .bind(base.user_id)
    .bind(&base.include_types)
    .bind(&base.exclude_types)
    .bind(&base.genres)
    .bind(base.favorite)
    .bind(base.played)
    .fetch_all(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    Ok((genre_names, tags, year_rows))
}

async fn emby_item_counts(
    State(state): State<AppState>,
    context: AuthContext,
    Query(query): Query<EmbyItemsQuery>,
) -> Result<Response, AuthError> {
    check_emby_user(&context, query.user_id)?;
    if query.parent_id.is_some() || query.recursive == Some(false) {
        return Ok(response(
            json!({"MovieCount":0,"MovieUnplayedCount":0,"SeriesCount":0,"EpisodeCount":0,"AlbumCount":0,"SongCount":0,"BoxSetCount":0,"ArtistCount":0}),
            StatusCode::OK,
        ));
    }
    let pattern = if let Some(term) = query.search_term.as_deref() {
        if term.len() > 256 || term.chars().any(char::is_control) {
            return Err(AuthError::BadRequest);
        }
        Some(format!("%{term}%"))
    } else {
        None
    };
    let include_types = query
        .include_item_types
        .as_deref()
        .map(parse_emby_csv)
        .transpose()?;
    let exclude_types = query
        .exclude_item_types
        .as_deref()
        .map(parse_emby_csv)
        .transpose()?;
    let ids = query.ids.as_deref().map(parse_emby_uuid_list).transpose()?;
    let years = query.years.as_deref().map(parse_emby_years).transpose()?;
    let (total, unplayed): (i64, i64) = emby_filtered_count(
        &state.pool,
        context.server_id,
        context.user_id,
        &pattern,
        &include_types,
        &exclude_types,
        &ids,
        query.is_favorite,
        query.is_played,
        &years,
    )
    .await?;
    Ok(response(
        json!({"MovieCount":total,"MovieUnplayedCount":unplayed,"SeriesCount":0,"EpisodeCount":0,"AlbumCount":0,"SongCount":0,"BoxSetCount":0,"ArtistCount":0}),
        StatusCode::OK,
    ))
}

async fn emby_item_exists(
    pool: &sqlx::PgPool,
    server_id: Uuid,
    item_id: Uuid,
) -> Result<bool, AuthError> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM media_items WHERE id=$1 AND server_id=$2)")
        .bind(item_id)
        .bind(server_id)
        .fetch_one(pool)
        .await
        .map_err(|_| AuthError::Unavailable)
}

async fn update_favorite(
    State(state): State<AppState>,
    context: AuthContext,
    user: Uuid,
    item: Uuid,
    add: bool,
) -> Result<Response, AuthError> {
    context.require_user(user)?;
    if !emby_item_exists(&state.pool, context.server_id, item).await? {
        return Err(AuthError::Forbidden);
    }
    let mut transaction = state
        .pool
        .begin()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if add {
        sqlx::query("INSERT INTO user_favorites(server_id,user_id,item_id) VALUES($1,$2,$3) ON CONFLICT DO NOTHING")
            .bind(context.server_id)
            .bind(context.user_id)
            .bind(item)
            .execute(&mut *transaction)
            .await
            .map_err(|_| AuthError::Unavailable)?;
    } else {
        sqlx::query("DELETE FROM user_favorites WHERE server_id=$1 AND user_id=$2 AND item_id=$3")
            .bind(context.server_id)
            .bind(context.user_id)
            .bind(item)
            .execute(&mut *transaction)
            .await
            .map_err(|_| AuthError::Unavailable)?;
    }
    let row: (bool, i32, Option<time::OffsetDateTime>, i64, Option<f64>) = sqlx::query_as(
        "SELECT COALESCE(d.played,FALSE),COALESCE(d.play_count,0),d.last_played_at,COALESCE(p.position_ms,0),CASE WHEN COALESCE(p.duration_ms,0)>0 THEN LEAST(p.position_ms::DOUBLE PRECISION/p.duration_ms::DOUBLE PRECISION*100.0,100.0) ELSE NULL::DOUBLE PRECISION END FROM (SELECT $1::uuid AS server_id,$2::uuid AS user_id,$3::uuid AS item_id) x LEFT JOIN user_item_data d ON d.server_id=x.server_id AND d.user_id=x.user_id AND d.item_id=x.item_id LEFT JOIN playback_progress p ON p.server_id=x.server_id AND p.user_id=x.user_id AND p.item_id=x.item_id",
    )
    .bind(context.server_id)
    .bind(context.user_id)
    .bind(item)
    .fetch_one(&mut *transaction)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let is_favorite: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM user_favorites WHERE server_id=$1 AND user_id=$2 AND item_id=$3)",
    )
    .bind(context.server_id)
    .bind(context.user_id)
    .bind(item)
    .fetch_one(&mut *transaction)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let (played, play_count, last_played_at, position_ms, played_percentage) = row;
    if let Some(event) = crate::emby_ws::user_data_changed_event(
        &mut transaction,
        context.server_id,
        context.user_id,
        item,
    )
    .await
    .map_err(|_| AuthError::Unavailable)?
    {
        crate::emby_ws::enqueue_user_data_changed(&mut transaction, context.server_id, event)
            .await
            .map_err(|_| AuthError::Unavailable)?;
    }
    transaction
        .commit()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let last_played_date = last_played_at.map(|value| {
        value
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap_or_default()
    });
    Ok(response(
        json!({
            "ItemId": item,
            "Key": item.to_string(),
            "Played": played,
            "PlayCount": play_count,
            "LastPlayedDate": last_played_date,
            "PlaybackPositionTicks": position_ms as i128 * 10_000,
            "PlayedPercentage": played_percentage,
            "IsFavorite": is_favorite,
            "Rating": null,
            "UnplayedItemCount": null,
            "Likes": null,
        }),
        StatusCode::OK,
    ))
}

async fn emby_mark_favorite(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath((user, item)): AxumPath<(Uuid, Uuid)>,
) -> Result<Response, AuthError> {
    update_favorite(State(state), context, user, item, true).await
}
async fn emby_unmark_favorite(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath((user, item)): AxumPath<(Uuid, Uuid)>,
) -> Result<Response, AuthError> {
    update_favorite(State(state), context, user, item, false).await
}

async fn emby_get_item(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
    Query(query): Query<EmbyItemsQuery>,
) -> Result<Response, AuthError> {
    check_emby_user(&context, query.user_id)?;
    get_item(State(state), context, AxumPath(id)).await
}

async fn emby_user_item(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath((user_id, item_id)): AxumPath<(Uuid, Uuid)>,
) -> Result<Response, AuthError> {
    context.require_user(user_id)?;
    let row: Option<(
        Uuid,
        String,
        Option<i32>,
        Option<f64>,
        Option<String>,
        Vec<String>,
        Vec<String>,
        bool,
        i32,
        Option<time::OffsetDateTime>,
        Option<f64>,
        i64,
        bool,
    )> = sqlx::query_as(
        r#"SELECT i.id,i.title,i.release_year,i.community_rating,i.overview,i.genres,i.actor_names,
                  COALESCE(d.played,FALSE),COALESCE(d.play_count,0),d.last_played_at,
                  CASE WHEN p.duration_ms>0
                       THEN LEAST(p.position_ms::DOUBLE PRECISION/p.duration_ms::DOUBLE PRECISION*100.0,100.0)
                       ELSE NULL::DOUBLE PRECISION END,
                  COALESCE(p.position_ms,0),
                  EXISTS(SELECT 1 FROM user_favorites f WHERE f.server_id=i.server_id AND f.user_id=$2 AND f.item_id=i.id)
           FROM media_items i
           LEFT JOIN user_item_data d ON d.server_id=i.server_id AND d.user_id=$2 AND d.item_id=i.id
           LEFT JOIN playback_progress p ON p.server_id=i.server_id AND p.user_id=$2 AND p.item_id=i.id
           WHERE i.server_id=$1 AND i.id=$3
             AND EXISTS (
                 SELECT 1 FROM media_versions v JOIN media_sources s ON s.id=v.source_id
                 WHERE v.item_id=i.id AND s.server_id=i.server_id
                   AND s.status='online' AND v.status='available' AND v.file_kind='video'
             )"#,
    )
    .bind(context.server_id)
    .bind(user_id)
    .bind(item_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let Some(row) = row else {
        return Err(AuthError::Forbidden);
    };
    let (
        id,
        name,
        year,
        rating,
        overview,
        genres,
        actors,
        played,
        play_count,
        last_played_at,
        played_percentage,
        position_ms,
        is_favorite,
    ) = row;
    let position_ticks = serde_json::json!(position_ms as i128 * 10_000);
    let last_played_date = last_played_at.map(|value| {
        value
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap_or_default()
    });
    Ok(response(
        json!({
            "Id": id,
            "Name": name,
            "Type": "Movie",
            "ServerId": context.server_id,
            "ProductionYear": year,
            "CommunityRating": rating,
            "Overview": overview,
            "Genres": genres,
            "People": actors.into_iter().map(|name| json!({"Name":name,"Type":"Actor"})).collect::<Vec<_>>(),
            "UserData": {
                "ItemId": id,
                "Key": id.to_string(),
                "IsFavorite": is_favorite,
                "Played": played,
                "PlayCount": play_count,
                "LastPlayedDate": last_played_date,
                "PlaybackPositionTicks": position_ticks,
                "PlayedPercentage": played_percentage,
                "UnplayedItemCount": null,
                "Rating": null,
                "Likes": null,
            }
        }),
        StatusCode::OK,
    ))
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

fn scrub_connection_config(config: &mut serde_json::Value) -> Result<Option<String>, AuthError> {
    let Some(object) = config.as_object_mut() else {
        return Err(AuthError::BadRequest);
    };
    let secret_value = object.remove("clientSecret");
    let secret = secret_value
        .as_ref()
        .and_then(|value| value.as_str().map(str::to_owned));
    if object.keys().any(|key| {
        let lower = key.to_ascii_lowercase();
        lower.contains("token") || lower.contains("password") || lower.contains("secret")
    }) || secret_value.is_some() && secret.is_none()
    {
        return Err(AuthError::BadRequest);
    }
    Ok(secret)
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
    let mut config = body.config;
    let client_secret = scrub_connection_config(&mut config)?;
    let encrypted_client_secret = encrypt_connection_credential(client_secret.as_deref())?;
    if body
        .oauth_state
        .as_ref()
        .is_some_and(|value| value.len() > 512 || value.chars().any(char::is_control))
    {
        return Err(AuthError::BadRequest);
    }
    let connection: ConnectionSummary = sqlx::query_as(
        "INSERT INTO media_source_connections(id,server_id,name,kind,endpoint,credential_ciphertext,config,oauth_state,client_secret_ciphertext) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) RETURNING id,name,kind,endpoint,config,(credential_ciphertext IS NOT NULL) AS has_credential,(oauth_state IS NOT NULL) AS oauth_state,drive_sync_cursor,status,last_error_code,created_at,updated_at",
    )
    .bind(Uuid::new_v4())
    .bind(context.server_id)
    .bind(body.name.trim())
    .bind(body.kind)
    .bind(body.endpoint)
    .bind(encrypted_credential)
    .bind(config)
    .bind(body.oauth_state)
    .bind(encrypted_client_secret)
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

fn valid_oauth_redirect(value: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(value) else {
        return false;
    };
    if url.username() != ""
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return false;
    }
    match url.scheme() {
        "https" => true,
        "http" => url.host_str().is_some_and(|host| {
            host.parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
        }),
        _ => false,
    }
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
        .ok_or(AuthError::BadRequest)?;
    if !valid_oauth_redirect(redirect_uri) {
        return Err(AuthError::BadRequest);
    }
    let callback_uri = format!(
        "{}/api/v1/media/oauth/google/callback",
        redirect_uri.trim_end_matches('/')
    );
    let state_value = Uuid::new_v4().to_string();
    let expires_at = OffsetDateTime::now_utc() + time::Duration::minutes(10);
    sqlx::query("UPDATE media_source_connections SET oauth_state=$3,oauth_expires_at=$4,status='configured',updated_at=clock_timestamp() WHERE id=$1 AND server_id=$2")
        .bind(id).bind(context.server_id).bind(&state_value).bind(expires_at).execute(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    let authorization_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fdrive.readonly&state={}&access_type=offline&prompt=consent",
        utf8_percent_encode(client_id, NON_ALPHANUMERIC),
        utf8_percent_encode(&callback_uri, NON_ALPHANUMERIC),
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

#[derive(Deserialize)]
struct GoogleOAuthCallbackQuery {
    state: String,
    code: Option<String>,
    error: Option<String>,
}

async fn complete_google_oauth(
    State(state): State<AppState>,
    Query(query): Query<GoogleOAuthCallbackQuery>,
) -> Result<Response, AuthError> {
    if query.state.is_empty()
        || query.state.len() > 512
        || query.code.as_ref().is_some_and(|code| {
            code.is_empty() || code.len() > 4096 || code.chars().any(char::is_control)
        })
        || query
            .error
            .as_ref()
            .is_some_and(|error| error.len() > 128 || error.chars().any(char::is_control))
        || query.state.chars().any(char::is_control)
    {
        return Err(AuthError::BadRequest);
    }
    let pending: Option<(Uuid, Uuid, serde_json::Value, Option<String>)> = sqlx::query_as(
        "SELECT id,server_id,config,client_secret_ciphertext FROM media_source_connections WHERE kind='google_drive' AND oauth_state=$1 AND oauth_expires_at>clock_timestamp()",
    )
    .bind(&query.state)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let Some((id, server_id, config, encrypted_client_secret)) = pending else {
        return Err(AuthError::Forbidden);
    };
    if query.error.is_some() {
        sqlx::query("UPDATE media_source_connections SET oauth_state=NULL,oauth_expires_at=NULL,status='error',last_error_code='oauth_denied',updated_at=clock_timestamp() WHERE id=$1 AND server_id=$2 AND oauth_state=$3")
            .bind(id).bind(server_id).bind(&query.state).execute(&state.pool).await.map_err(|_|AuthError::Unavailable)?;
        return Ok((
            StatusCode::OK,
            Json(json!({"Message":"Google Drive authorization was not completed."})),
        )
            .into_response());
    }
    let code = query.code.as_deref().ok_or(AuthError::BadRequest)?;
    let client_id = config
        .get("clientId")
        .and_then(serde_json::Value::as_str)
        .ok_or(AuthError::Unavailable)?;
    let client_secret = crate::cloud::decrypt_credential_value(encrypted_client_secret.as_deref())?
        .unwrap_or_default();
    let redirect_base = config
        .get("redirectUri")
        .and_then(serde_json::Value::as_str)
        .ok_or(AuthError::Unavailable)?;
    if !valid_oauth_redirect(redirect_base) {
        return Err(AuthError::Unavailable);
    }
    let redirect_uri = format!(
        "{}/api/v1/media/oauth/google/callback",
        redirect_base.trim_end_matches('/')
    );
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(false)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|_| AuthError::Unavailable)?;
    let token_response = client
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("client_id", client_id),
            ("client_secret", client_secret.as_str()),
            ("code", code),
            ("grant_type", "authorization_code"),
            ("redirect_uri", redirect_uri.as_str()),
        ])
        .send()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if !token_response.status().is_success() {
        return Err(AuthError::Unavailable);
    }
    let token: serde_json::Value = token_response
        .json()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let refresh_token = token
        .get("refresh_token")
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or(AuthError::Unavailable)?;
    let encrypted = encrypt_connection_credential(Some(refresh_token))?;
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let updated = sqlx::query("UPDATE media_source_connections SET credential_ciphertext=$4,oauth_state=NULL,oauth_expires_at=NULL,drive_page_token=NULL,drive_sync_cursor=NULL,status='configured',last_error_code=NULL,updated_at=clock_timestamp() WHERE id=$1 AND server_id=$2 AND oauth_state=$3 AND oauth_expires_at>clock_timestamp()")
        .bind(id).bind(server_id).bind(query.state).bind(encrypted).execute(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
    if updated.rows_affected() != 1 {
        return Err(AuthError::Forbidden);
    }
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok((
        StatusCode::OK,
        Json(json!({"Message":"Google Drive authorization completed. You may close this window."})),
    )
        .into_response())
}

async fn revoke_oauth(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let result = sqlx::query("UPDATE media_source_connections SET credential_ciphertext=NULL,client_secret_ciphertext=NULL,oauth_state=NULL,oauth_expires_at=NULL,status='configured',last_error_code=NULL,updated_at=clock_timestamp() WHERE id=$1 AND server_id=$2 AND kind='google_drive'")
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

fn validate_collection_definition(definition: &serde_json::Value) -> Result<(), AuthError> {
    let Some(object) = definition.as_object() else {
        return Err(AuthError::BadRequest);
    };
    for key in object.keys() {
        if !matches!(
            key.as_str(),
            "unwatchedOnly"
                | "excludeTitle"
                | "minYear"
                | "maxYear"
                | "minRating"
                | "hdr"
                | "countries"
                | "languages"
                | "genres"
                | "actors"
                | "any"
                | "all"
                | "not"
        ) {
            return Err(AuthError::BadRequest);
        }
    }
    if object
        .get("unwatchedOnly")
        .is_some_and(|value| !value.is_boolean())
        || object.get("hdr").is_some_and(|value| !value.is_boolean())
    {
        return Err(AuthError::BadRequest);
    }
    if object.get("excludeTitle").is_some_and(|value| {
        value.as_str().is_none_or(|value| {
            value.is_empty() || value.len() > 256 || value.chars().any(char::is_control)
        })
    }) {
        return Err(AuthError::BadRequest);
    }
    for key in ["minYear", "maxYear"] {
        if object.get(key).is_some_and(|value| {
            value
                .as_i64()
                .is_none_or(|value| !(1800..=3000).contains(&value))
        }) {
            return Err(AuthError::BadRequest);
        }
    }
    if object.get("minRating").is_some_and(|value| {
        value
            .as_f64()
            .is_none_or(|value| !(0.0..=10.0).contains(&value))
    }) {
        return Err(AuthError::BadRequest);
    }
    for key in ["countries", "languages", "genres", "actors"] {
        if let Some(value) = object.get(key) {
            let Some(values) = value.as_array() else {
                return Err(AuthError::BadRequest);
            };
            if values.len() > 100
                || values.iter().any(|value| {
                    value.as_str().is_none_or(|value| {
                        value.is_empty() || value.len() > 128 || value.chars().any(char::is_control)
                    })
                })
            {
                return Err(AuthError::BadRequest);
            }
        }
    }
    for key in ["any", "all", "not"] {
        if object.get(key).is_some_and(|value| !value.is_array()) {
            return Err(AuthError::BadRequest);
        }
    }
    Ok(())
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
    validate_collection_definition(&body.definition)?;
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
    validate_collection_definition(&body.definition)?;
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
    let actors = definition_strings(&definition, "actors");
    let _any_titles = definition_strings(&definition, "any").map(|values| {
        values
            .iter()
            .map(|value| format!("%{value}%"))
            .collect::<Vec<_>>()
    });
    let _all_titles = definition_strings(&definition, "all").map(|values| {
        values
            .iter()
            .map(|value| format!("%{value}%"))
            .collect::<Vec<_>>()
    });
    let _not_titles = definition_strings(&definition, "not").map(|values| {
        values
            .iter()
            .map(|value| format!("%{value}%"))
            .collect::<Vec<_>>()
    });
    let total: i64 = sqlx::query_scalar(
        "SELECT count(DISTINCT i.id) FROM media_items i JOIN media_versions v ON v.item_id=i.id JOIN media_sources s ON s.id=v.source_id LEFT JOIN playback_progress p ON p.server_id=i.server_id AND p.user_id=$1 AND p.item_id=i.id WHERE i.server_id=$2 AND v.status='available' AND v.file_kind='video' AND ($3::text IS NULL OR i.title ILIKE $3) AND ($4::text IS NULL OR i.title NOT ILIKE $4) AND ($5::boolean=FALSE OR COALESCE(p.completed,FALSE)=FALSE) AND ($6::int IS NULL OR i.release_year >= $6) AND ($7::int IS NULL OR i.release_year <= $7) AND ($8::double precision IS NULL OR i.community_rating >= $8) AND ($9::boolean IS NULL OR i.hdr=$9) AND ($10::text[] IS NULL OR i.country_codes && $10) AND ($11::text[] IS NULL OR i.languages && $11) AND ($12::text[] IS NULL OR i.genres && $12) AND ($13::text[] IS NULL OR i.actor_names && $13) AND (COALESCE(cardinality($14::text[]),0)=0 OR EXISTS (SELECT 1 FROM unnest($14::text[]) needle WHERE i.title ILIKE needle)) AND (COALESCE(cardinality($15::text[]),0)=0 OR NOT EXISTS (SELECT 1 FROM unnest($15::text[]) needle WHERE i.title NOT ILIKE needle)) AND NOT EXISTS (SELECT 1 FROM unnest(COALESCE($16::text[],'{}')) needle WHERE i.title ILIKE needle)",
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
    .bind(&actors)
    .bind(&_any_titles)
    .bind(&_all_titles)
    .bind(&_not_titles)
    .fetch_one(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let items: Vec<ItemSummary> = sqlx::query_as(
        "SELECT i.id,i.title,i.media_type,i.created_at,i.updated_at,v.id AS version_id FROM media_items i JOIN media_versions v ON v.item_id=i.id JOIN media_sources s ON s.id=v.source_id LEFT JOIN playback_progress p ON p.server_id=i.server_id AND p.user_id=$1 AND p.item_id=i.id WHERE i.server_id=$2 AND v.status='available' AND v.file_kind='video' AND ($3::text IS NULL OR i.title ILIKE $3) AND ($4::text IS NULL OR i.title NOT ILIKE $4) AND ($5::boolean=FALSE OR COALESCE(p.completed,FALSE)=FALSE) AND ($6::int IS NULL OR i.release_year >= $6) AND ($7::int IS NULL OR i.release_year <= $7) AND ($8::double precision IS NULL OR i.community_rating >= $8) AND ($9::boolean IS NULL OR i.hdr=$9) AND ($10::text[] IS NULL OR i.country_codes && $10) AND ($11::text[] IS NULL OR i.languages && $11) AND ($12::text[] IS NULL OR i.genres && $12) AND ($13::text[] IS NULL OR i.actor_names && $13) AND (COALESCE(cardinality($14::text[]),0)=0 OR EXISTS (SELECT 1 FROM unnest($14::text[]) needle WHERE i.title ILIKE needle)) AND (COALESCE(cardinality($15::text[]),0)=0 OR NOT EXISTS (SELECT 1 FROM unnest($15::text[]) needle WHERE i.title NOT ILIKE needle)) AND NOT EXISTS (SELECT 1 FROM unnest(COALESCE($16::text[],'{}')) needle WHERE i.title ILIKE needle) ORDER BY i.title,i.id LIMIT $17 OFFSET $18",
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
    .bind(&actors)
    .bind(&_any_titles)
    .bind(&_all_titles)
    .bind(&_not_titles)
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

async fn refresh_item_metadata(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let exists: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM media_items WHERE id=$1 AND server_id=$2")
            .bind(id)
            .bind(context.server_id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(|_| AuthError::Unavailable)?;
    if exists.is_none() {
        return Err(AuthError::Forbidden);
    }
    let task = crate::tasks::enqueue_with_executor(
        &mut *tx,
        "media.metadata",
        serde_json::json!({"item_id": id, "force_provider": true}),
        Some(&format!("media-metadata-refresh:{id}:{}", Uuid::new_v4())),
        crate::tasks::EnqueueOptions {
            priority: 20,
            max_attempts: 4,
            available_at: None,
        },
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(response(
        serde_json::json!({"ItemId":id,"TaskId":task.id,"Status":"queued"}),
        StatusCode::ACCEPTED,
    ))
}

async fn update_item_metadata(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
    Json(body): Json<ItemMetadataUpdate>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    if body.title.as_ref().is_some_and(|value| {
        value.trim().is_empty() || value.len() > 1024 || value.chars().any(char::is_control)
    }) || body
        .release_year
        .is_some_and(|value| !(1800..=3000).contains(&value))
        || body
            .community_rating
            .is_some_and(|value| !value.is_finite() || !(0.0..=10.0).contains(&value))
        || body.tmdb_id.is_some_and(|value| value <= 0)
        || body.original_title.as_ref().is_some_and(|value| {
            value.is_empty() || value.len() > 1024 || value.chars().any(char::is_control)
        })
        || body
            .overview
            .as_ref()
            .is_some_and(|value| value.len() > 8192 || value.chars().any(char::is_control))
        || body
            .poster_path
            .as_ref()
            .is_some_and(|value| !valid_provider_image_path(value))
        || body
            .backdrop_path
            .as_ref()
            .is_some_and(|value| !valid_provider_image_path(value))
        || !valid_metadata_list(&body.country_codes)
        || !valid_metadata_list(&body.languages)
        || !valid_metadata_list(&body.genres)
        || !valid_metadata_list(&body.actor_names)
    {
        return Err(AuthError::BadRequest);
    }
    let result = sqlx::query("UPDATE media_items SET title=COALESCE($3,title),normalized_title=COALESCE($4,normalized_title),release_year=COALESCE($5,release_year),community_rating=COALESCE($6,community_rating),country_codes=COALESCE($7,country_codes),languages=COALESCE($8,languages),genres=COALESCE($9,genres),actor_names=COALESCE($10,actor_names),hdr=COALESCE($11,hdr),metadata_locked=COALESCE($12,metadata_locked),tmdb_id=COALESCE($13,tmdb_id),original_title=COALESCE($14,original_title),overview=COALESCE($15,overview),poster_path=COALESCE($16,poster_path),backdrop_path=COALESCE($17,backdrop_path),metadata_source='user',updated_at=clock_timestamp() WHERE id=$1 AND server_id=$2")
        .bind(id).bind(context.server_id).bind(body.title.as_deref().map(str::trim))
        .bind(body.title.as_deref().map(|value|value.chars().flat_map(char::to_lowercase).filter(|value|value.is_alphanumeric()).collect::<String>()))
        .bind(body.release_year).bind(body.community_rating).bind(body.country_codes).bind(body.languages).bind(body.genres).bind(body.actor_names).bind(body.hdr).bind(body.locked)
        .execute(&state.pool).await.map_err(|_|AuthError::Unavailable)?;
    if result.rows_affected() != 1 {
        return Err(AuthError::Forbidden);
    }
    get_item(State(state), context, AxumPath(id)).await
}

#[derive(Deserialize)]
struct MergeItemsRequest {
    candidate_id: Uuid,
}

async fn merge_items(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
    Json(body): Json<MergeItemsRequest>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    if id == body.candidate_id {
        return Err(AuthError::BadRequest);
    }
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let rows:Vec<(Uuid,String,bool)>=sqlx::query_as("SELECT id,normalized_title,metadata_locked FROM media_items WHERE server_id=$1 AND id IN ($2,$3) ORDER BY id FOR UPDATE").bind(context.server_id).bind(id).bind(body.candidate_id).fetch_all(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
    if rows.len() != 2 || rows.iter().any(|row| row.2) {
        return Err(AuthError::Forbidden);
    }
    let primary = rows
        .iter()
        .find(|row| row.0 == id)
        .ok_or(AuthError::Forbidden)?;
    let candidate = rows
        .iter()
        .find(|row| row.0 == body.candidate_id)
        .ok_or(AuthError::Forbidden)?;
    if primary.1.is_empty() || primary.1 != candidate.1 {
        return Err(AuthError::BadRequest);
    }
    sqlx::query("UPDATE playback_sessions SET item_id=$1 WHERE server_id=$3 AND item_id=$2 AND state IN ('playing','paused')").bind(id).bind(body.candidate_id).bind(context.server_id).execute(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
    sqlx::query("UPDATE playback_progress AS target SET position_ms=source.position_ms,duration_ms=source.duration_ms,version_id=source.version_id,sequence=GREATEST(target.sequence,source.sequence),completed=target.completed OR source.completed,session_order=GREATEST(target.session_order,source.session_order),updated_at=clock_timestamp() FROM playback_progress AS source WHERE source.server_id=$1 AND source.item_id=$3 AND target.server_id=$1 AND target.user_id=source.user_id AND target.item_id=$2")
        .bind(context.server_id).bind(id).bind(body.candidate_id).execute(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
    sqlx::query("DELETE FROM playback_progress source WHERE source.server_id=$1 AND source.item_id=$3 AND EXISTS (SELECT 1 FROM playback_progress target WHERE target.server_id=$1 AND target.user_id=source.user_id AND target.item_id=$2)")
        .bind(context.server_id).bind(id).bind(body.candidate_id).execute(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
    sqlx::query("UPDATE playback_progress source SET item_id=$1 WHERE server_id=$3 AND item_id=$2")
        .bind(id)
        .bind(body.candidate_id)
        .bind(context.server_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| AuthError::Unavailable)?;
    sqlx::query("UPDATE user_item_data AS target SET played=target.played OR source.played,play_count=target.play_count+source.play_count,last_played_at=GREATEST(target.last_played_at,source.last_played_at) FROM user_item_data AS source WHERE source.server_id=$1 AND source.item_id=$3 AND target.server_id=$1 AND target.user_id=source.user_id AND target.item_id=$2")
        .bind(context.server_id).bind(id).bind(body.candidate_id).execute(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
    sqlx::query("DELETE FROM user_item_data source WHERE source.server_id=$1 AND source.item_id=$3 AND EXISTS (SELECT 1 FROM user_item_data target WHERE target.server_id=$1 AND target.user_id=source.user_id AND target.item_id=$2)")
        .bind(context.server_id).bind(id).bind(body.candidate_id).execute(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
    sqlx::query("UPDATE user_item_data source SET item_id=$1 WHERE server_id=$3 AND item_id=$2")
        .bind(id)
        .bind(body.candidate_id)
        .bind(context.server_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| AuthError::Unavailable)?;
    sqlx::query("UPDATE media_versions SET item_id=$1,updated_at=clock_timestamp() WHERE item_id=$2 AND source_id IN (SELECT id FROM media_sources WHERE server_id=$3)").bind(id).bind(body.candidate_id).bind(context.server_id).execute(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
    sqlx::query("INSERT INTO media_item_aliases(server_id,item_id,alias,normalized_alias,source) SELECT server_id,$1,alias,normalized_alias,source FROM media_item_aliases WHERE server_id=$2 AND item_id=$3 ON CONFLICT(server_id,item_id,normalized_alias) DO NOTHING").bind(id).bind(context.server_id).bind(body.candidate_id).execute(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
    sqlx::query("DELETE FROM media_items WHERE id=$1 AND server_id=$2")
        .bind(body.candidate_id)
        .bind(context.server_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    get_item(State(state), context, AxumPath(id)).await
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ItemMetadataUpdate {
    title: Option<String>,
    release_year: Option<i32>,
    community_rating: Option<f64>,
    country_codes: Option<Vec<String>>,
    languages: Option<Vec<String>>,
    genres: Option<Vec<String>>,
    actor_names: Option<Vec<String>>,
    hdr: Option<bool>,
    locked: Option<bool>,
    tmdb_id: Option<i64>,
    original_title: Option<String>,
    overview: Option<String>,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
}

fn valid_provider_image_path(value: &str) -> bool {
    value.starts_with('/')
        && value.len() <= 512
        && !value.contains("..")
        && !value.contains('\\')
        && !value.chars().any(char::is_control)
}

fn valid_metadata_list(values: &Option<Vec<String>>) -> bool {
    values.as_ref().is_none_or(|items| {
        items.len() <= 100
            && items.iter().all(|value| {
                !value.trim().is_empty()
                    && value.len() <= 128
                    && !value.chars().any(char::is_control)
            })
    })
}

fn artwork_url(item_id: Uuid, kind: &str) -> String {
    format!("/api/v1/media/items/{item_id}/artwork/{kind}")
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct EmbyArtworkQuery {
    max_width: Option<u32>,
    max_height: Option<u32>,
}

async fn emby_item_artwork(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath((id, kind, index)): AxumPath<(Uuid, String, String)>,
    Query(query): Query<EmbyArtworkQuery>,
) -> Result<Response, AuthError> {
    if index != "0" {
        return Err(AuthError::Forbidden);
    }
    let kind = match kind.to_ascii_lowercase().as_str() {
        "primary" | "poster" => "poster",
        "backdrop" | "fanart" => "backdrop",
        _ => return Err(AuthError::BadRequest),
    };
    let path: Option<String> = if kind == "poster" {
        sqlx::query_scalar("SELECT poster_path FROM media_items WHERE id=$1 AND server_id=$2")
            .bind(id)
            .bind(context.server_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(|_| AuthError::Unavailable)?
            .flatten()
    } else {
        sqlx::query_scalar("SELECT backdrop_path FROM media_items WHERE id=$1 AND server_id=$2")
            .bind(id)
            .bind(context.server_id)
            .fetch_optional(&state.pool)
            .await
            .map_err(|_| AuthError::Unavailable)?
            .flatten()
    };
    let path = path.ok_or(AuthError::Forbidden)?;
    let max_dimension = query
        .max_width
        .into_iter()
        .chain(query.max_height)
        .max()
        .unwrap_or(if kind == "poster" { 342 } else { 780 })
        .clamp(64, 1280);
    let width = match max_dimension {
        0..=100 => "w92",
        101..=170 => "w154",
        171..=250 => "w185",
        251..=400 => "w342",
        401..=600 => "w500",
        _ => "w780",
    };
    proxy_provider_image(&path, width).await
}

async fn get_item_artwork(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath((id, kind)): AxumPath<(Uuid, String)>,
) -> Result<Response, AuthError> {
    let path: Option<String> = match kind.as_str() {
        "poster" => {
            sqlx::query_scalar("SELECT poster_path FROM media_items WHERE id=$1 AND server_id=$2")
                .bind(id)
                .bind(context.server_id)
                .fetch_optional(&state.pool)
                .await
                .map_err(|_| AuthError::Unavailable)?
                .flatten()
        }
        "backdrop" => {
            sqlx::query_scalar("SELECT backdrop_path FROM media_items WHERE id=$1 AND server_id=$2")
                .bind(id)
                .bind(context.server_id)
                .fetch_optional(&state.pool)
                .await
                .map_err(|_| AuthError::Unavailable)?
                .flatten()
        }
        _ => return Err(AuthError::BadRequest),
    };
    proxy_provider_image(
        &path.ok_or(AuthError::Forbidden)?,
        if kind == "poster" { "w342" } else { "w780" },
    )
    .await
}

async fn proxy_provider_image(path: &str, width: &str) -> Result<Response, AuthError> {
    if !valid_provider_image_path(path)
        || !matches!(
            width,
            "w92" | "w154" | "w185" | "w342" | "w500" | "w780" | "original"
        )
    {
        return Err(AuthError::Forbidden);
    }
    let url = reqwest::Url::parse(&format!("https://image.tmdb.org/t/p/{width}{path}"))
        .map_err(|_| AuthError::BadRequest)?;
    let upstream = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| AuthError::Unavailable)?
        .get(url)
        .send()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if !upstream.status().is_success() {
        return Err(AuthError::Unavailable);
    }
    let content_type = upstream
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_owned();
    if !content_type.starts_with("image/") {
        return Err(AuthError::Unavailable);
    }
    let body = upstream.bytes().await.map_err(|_| AuthError::Unavailable)?;
    if body.len() > 8 * 1024 * 1024 {
        return Err(AuthError::Unavailable);
    }
    let mut response = Response::new(body.into());
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        content_type
            .parse()
            .unwrap_or_else(|_| "application/octet-stream".parse().unwrap()),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        "private, max-age=86400".parse().unwrap(),
    );
    Ok(response)
}

async fn get_item(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    let mut item: ItemInfo = sqlx::query_as("SELECT id,title,media_type,created_at,updated_at,release_year,community_rating,hdr,normalized_title,metadata_locked,genres,actor_names,tmdb_id,original_title,overview,poster_path,backdrop_path,NULL::text AS poster_url,NULL::text AS backdrop_url FROM media_items WHERE id=$1 AND server_id=$2")
        .bind(id).bind(context.server_id).fetch_optional(&state.pool).await.map_err(|_| AuthError::Unavailable)?.ok_or(AuthError::Forbidden)?;
    item.poster_url = item
        .poster_path
        .as_ref()
        .filter(|path| valid_provider_image_path(path))
        .map(|_| artwork_url(item.id, "poster"));
    item.backdrop_url = item
        .backdrop_path
        .as_ref()
        .filter(|path| valid_provider_image_path(path))
        .map(|_| artwork_url(item.id, "backdrop"));
    let versions: Vec<VersionSummary> = sqlx::query_as("SELECT v.id,v.item_id,v.source_id,v.relative_path,v.file_kind,v.size_bytes,v.mtime_ns,v.status,v.probe_status,(v.reference_uri IS NOT NULL) AS is_reference,v.created_at,v.updated_at FROM media_versions v JOIN media_sources s ON s.id=v.source_id WHERE v.item_id=$1 AND s.server_id=$2 ORDER BY v.status,v.id")
        .bind(id).bind(context.server_id).fetch_all(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    Ok(response(ItemDetail { item, versions }, StatusCode::OK))
}
