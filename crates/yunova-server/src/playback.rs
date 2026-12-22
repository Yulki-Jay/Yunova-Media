//! Playback session, stream and PlaybackInfo routes.
pub(crate) mod checkin;
pub(crate) mod info;
pub mod worker;

use std::{
    io::{ErrorKind, SeekFrom},
    path::PathBuf,
};

use axum::{
    Router,
    body::Body,
    extract::{Path as AxumPath, Query, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::Engine as _;
use bytes::Bytes;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tokio_stream::StreamExt;

use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt},
    sync::mpsc,
};
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{self, AuthContext, AuthError},
};

#[derive(Debug, FromRow)]
struct VersionPath {
    item_id: Option<Uuid>,
    relative_path: String,
    canonical_root: String,
    reference_uri: Option<String>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionRequest {
    item_id: Uuid,
    version_id: Uuid,
    duration_ms: Option<i64>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProgressRequest {
    session_id: Uuid,
    position_ms: i64,
    duration_ms: Option<i64>,
    sequence: i64,
    state: String,
}
#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
struct SessionResponse {
    id: Uuid,
    item_id: Uuid,
    version_id: Uuid,
    state: String,
    position_ms: i64,
    duration_ms: i64,
    sequence: i64,
    session_order: i64,
}

#[derive(Debug, Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
struct ProgressSummary {
    item_id: Uuid,
    version_id: Uuid,
    position_ms: i64,
    duration_ms: i64,
    sequence: i64,
    completed: bool,
    session_order: i64,
}

pub(super) fn response(value: impl Serialize, status: StatusCode) -> Response {
    (
        status,
        [(header::CACHE_CONTROL, "no-store")],
        axum::Json(value),
    )
        .into_response()
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionCreated {
    #[serde(flatten)]
    session: SessionResponse,
    stream_token: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StreamQuery {
    stream_token: Option<String>,
    api_key: Option<String>,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .merge(info::versioned_routes())
        .merge(info::emby_routes())
        .merge(checkin::emby_routes())
        .route("/api/v1/playback/sessions", post(start_session))
        .route(
            "/api/v1/playback/sessions/{id}/progress",
            post(report_progress),
        )
        .route("/api/v1/playback/sessions/{id}", post(stop_session))
        .route("/api/v1/playback/progress/{item_id}", get(get_progress))
        .route(
            "/api/v1/playback/items/{version_id}/stream-token",
            post(refresh_stream_token),
        )
        .route(
            "/api/v1/playback/stream/{version_id}",
            get(stream_version).head(stream_version),
        )
}

async fn find_version(
    pool: &sqlx::PgPool,
    context: &AuthContext,
    version_id: Uuid,
) -> Result<VersionPath, AuthError> {
    sqlx::query_as("SELECT v.item_id,v.relative_path,s.canonical_root,v.reference_uri FROM media_versions v JOIN media_sources s ON s.id=v.source_id WHERE v.id=$1 AND s.server_id=$2 AND v.status='available'")
        .bind(version_id).bind(context.server_id).fetch_optional(pool).await.map_err(|_|AuthError::Unavailable)?.ok_or(AuthError::Forbidden)
}

pub async fn find_session_stream_token(
    pool: &sqlx::PgPool,
    context: &AuthContext,
    version_id: Uuid,
) -> Result<String, AuthError> {
    let token = Uuid::new_v4().to_string();
    let result = sqlx::query("INSERT INTO playback_stream_grants(id,session_id,server_id,user_id,device_id,version_id,token_hash,expires_at) SELECT $1,p.id,$2,$3,p.device_id,$5,$6,clock_timestamp()+INTERVAL '10 minutes' FROM playback_sessions p WHERE p.server_id=$2 AND p.user_id=$3 AND p.device_id=$4 AND p.version_id=$5 AND p.state NOT IN ('stopped','ended') ORDER BY p.session_order DESC LIMIT 1")
        .bind(Uuid::new_v4()).bind(context.server_id).bind(context.user_id).bind(context.device_id).bind(version_id).bind(auth::token_hash(&token)).execute(pool).await.map_err(|_|AuthError::Unavailable)?;
    if result.rows_affected() != 1 {
        return Err(AuthError::Forbidden);
    }
    Ok(token)
}

async fn start_session(
    State(state): State<AppState>,
    context: AuthContext,
    axum::Json(body): axum::Json<SessionRequest>,
) -> Result<Response, AuthError> {
    if body.duration_ms.unwrap_or(0) < 0 {
        return Err(AuthError::BadRequest);
    }
    let version = find_version(&state.pool, &context, body.version_id).await?;
    if version.item_id != Some(body.item_id) {
        return Err(AuthError::Forbidden);
    }
    let id = Uuid::new_v4();
    let stream_token = Uuid::new_v4().to_string();
    let duration = body.duration_ms.unwrap_or(0);
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let result: SessionResponse = sqlx::query_as("INSERT INTO playback_sessions(id,server_id,user_id,device_id,item_id,version_id,duration_ms) VALUES($1,$2,$3,$4,$5,$6,$7) RETURNING id,item_id,version_id,state,position_ms,duration_ms,sequence,session_order")
        .bind(id).bind(context.server_id).bind(context.user_id).bind(context.device_id).bind(body.item_id).bind(body.version_id).bind(duration).fetch_one(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
    sqlx::query("INSERT INTO playback_stream_grants(id,session_id,server_id,user_id,device_id,version_id,token_hash,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7,clock_timestamp()+INTERVAL '10 minutes')")
        .bind(Uuid::new_v4()).bind(id).bind(context.server_id).bind(context.user_id).bind(context.device_id).bind(body.version_id).bind(auth::token_hash(&stream_token)).execute(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    let response = SessionCreated {
        session: result,
        stream_token,
    };
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        axum::Json(response),
    )
        .into_response())
}

async fn report_progress(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
    axum::Json(body): axum::Json<ProgressRequest>,
) -> Result<Response, AuthError> {
    if id != body.session_id
        || body.position_ms < 0
        || body.sequence < 0
        || !matches!(
            body.state.as_str(),
            "playing" | "paused" | "stopped" | "ended"
        )
    {
        return Err(AuthError::BadRequest);
    }
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let result: Option<SessionResponse> = sqlx::query_as("UPDATE playback_sessions SET position_ms=$4,duration_ms=COALESCE($5,duration_ms),state=$6,sequence=$7,last_reported_at=clock_timestamp(),ended_at=CASE WHEN $6 IN ('stopped','ended') THEN clock_timestamp() ELSE ended_at END WHERE id=$1 AND server_id=$2 AND user_id=$3 AND sequence<$7 RETURNING id,item_id,version_id,state,position_ms,duration_ms,sequence,session_order")
        .bind(id).bind(context.server_id).bind(context.user_id).bind(body.position_ms).bind(body.duration_ms).bind(&body.state).bind(body.sequence).fetch_optional(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
    let Some(result) = result else {
        return Err(AuthError::RateLimited);
    };
    sqlx::query("INSERT INTO playback_progress(server_id,user_id,item_id,version_id,position_ms,duration_ms,sequence,completed,session_order) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT(server_id,user_id,item_id) DO UPDATE SET position_ms=EXCLUDED.position_ms,duration_ms=EXCLUDED.duration_ms,version_id=EXCLUDED.version_id,sequence=EXCLUDED.sequence,completed=EXCLUDED.completed,session_order=EXCLUDED.session_order,updated_at=clock_timestamp() WHERE (playback_progress.session_order,playback_progress.sequence)<(EXCLUDED.session_order,EXCLUDED.sequence)")
        .bind(context.server_id).bind(context.user_id).bind(result.item_id).bind(result.version_id).bind(result.position_ms).bind(result.duration_ms).bind(result.sequence).bind(result.state == "ended").bind(result.session_order).execute(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
    sqlx::query("UPDATE playback_stream_grants SET expires_at=clock_timestamp()+INTERVAL '10 minutes' WHERE session_id=$1 AND revoked_at IS NULL")
        .bind(id).execute(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
    if result.state == "ended" || result.state == "stopped" {
        sqlx::query("UPDATE playback_stream_grants SET revoked_at=clock_timestamp() WHERE session_id=$1 AND revoked_at IS NULL")
            .bind(id).execute(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
    }
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok((StatusCode::OK, axum::Json(result)).into_response())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct StreamTokenResponse {
    stream_token: String,
}

async fn refresh_stream_token(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(version_id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    let stream_token = find_session_stream_token(&state.pool, &context, version_id).await?;
    Ok((
        StatusCode::OK,
        [(header::CACHE_CONTROL, "no-store")],
        axum::Json(StreamTokenResponse { stream_token }),
    )
        .into_response())
}

async fn get_progress(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(item_id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    let progress: Option<ProgressSummary> = sqlx::query_as("SELECT p.item_id,p.version_id,p.position_ms,p.duration_ms,p.sequence,p.completed,p.session_order FROM playback_progress p JOIN media_items i ON i.id=p.item_id AND i.server_id=p.server_id WHERE p.server_id=$1 AND p.user_id=$2 AND p.item_id=$3")
        .bind(context.server_id).bind(context.user_id).bind(item_id).fetch_optional(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    Ok(match progress {
        Some(value) => (StatusCode::OK, axum::Json(value)).into_response(),
        None => StatusCode::NO_CONTENT.into_response(),
    })
}

async fn stop_session(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    let result=sqlx::query("UPDATE playback_sessions SET state='stopped',ended_at=clock_timestamp(),last_reported_at=clock_timestamp() WHERE id=$1 AND server_id=$2 AND user_id=$3 AND state NOT IN ('stopped','ended')").bind(id).bind(context.server_id).bind(context.user_id).execute(&state.pool).await.map_err(|_|AuthError::Unavailable)?;
    if result.rows_affected() != 1 {
        return Err(AuthError::Forbidden);
    }
    sqlx::query("UPDATE playback_stream_grants SET revoked_at=clock_timestamp() WHERE session_id=$1 AND revoked_at IS NULL")
        .bind(id).execute(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

fn parse_range(headers: &HeaderMap, size: u64) -> Result<(u64, u64, StatusCode), StatusCode> {
    let Some(value) = headers.get(header::RANGE) else {
        return Ok((0, size.saturating_sub(1), StatusCode::OK));
    };
    let text = value.to_str().map_err(|_| StatusCode::BAD_REQUEST)?;
    let Some(raw) = text.strip_prefix("bytes=") else {
        return Err(StatusCode::BAD_REQUEST);
    };
    if raw.contains(',') {
        return Err(StatusCode::BAD_REQUEST);
    }
    let (start, end) = raw.split_once('-').ok_or(StatusCode::BAD_REQUEST)?;
    if size == 0 {
        return Err(StatusCode::RANGE_NOT_SATISFIABLE);
    }
    if start.is_empty() {
        let suffix = end.parse::<u64>().map_err(|_| StatusCode::BAD_REQUEST)?;
        if suffix == 0 {
            return Err(StatusCode::RANGE_NOT_SATISFIABLE);
        }
        let count = suffix.min(size);
        return Ok((size - count, size - 1, StatusCode::PARTIAL_CONTENT));
    }
    let start = start.parse::<u64>().map_err(|_| StatusCode::BAD_REQUEST)?;
    if start >= size {
        return Err(StatusCode::RANGE_NOT_SATISFIABLE);
    }
    let end = if end.is_empty() {
        size - 1
    } else {
        end.parse::<u64>()
            .map_err(|_| StatusCode::BAD_REQUEST)?
            .min(size - 1)
    };
    if end < start {
        return Err(StatusCode::RANGE_NOT_SATISFIABLE);
    }
    Ok((start, end, StatusCode::PARTIAL_CONTENT))
}

async fn stream_grant(
    pool: &sqlx::PgPool,
    version_id: Uuid,
    token: &str,
) -> Result<VersionPath, AuthError> {
    if token.len() > 128 {
        return Err(AuthError::Unauthorized);
    }
    sqlx::query_as("SELECT v.item_id,v.relative_path,s.canonical_root,v.reference_uri FROM playback_stream_grants g JOIN playback_sessions p ON p.id=g.session_id AND p.server_id=g.server_id AND p.user_id=g.user_id AND p.device_id=g.device_id AND p.version_id=g.version_id JOIN media_versions v ON v.id=g.version_id JOIN media_sources s ON s.id=v.source_id AND s.server_id=g.server_id WHERE g.token_hash=$1 AND g.version_id=$2 AND g.revoked_at IS NULL AND g.expires_at>clock_timestamp() AND p.state NOT IN ('stopped','ended') AND v.status='available'")
        .bind(auth::token_hash(token)).bind(version_id).fetch_optional(pool).await.map_err(|_| AuthError::Unavailable)?.ok_or(AuthError::Unauthorized)
}

async fn stream_from_user_auth(
    pool: &sqlx::PgPool,
    version_id: Uuid,
    headers: &HeaderMap,
    api_key: Option<&str>,
) -> Result<VersionPath, AuthError> {
    let metadata = auth::parse_credentials(headers, api_key)?;
    let server = auth::server(pool).await?;
    let context = auth::authenticate(pool, server.id, &metadata).await?;
    find_version(pool, &context, version_id).await
}

async fn stream_remote_reference(
    reference: &str,
    method: Method,
    headers: &HeaderMap,
) -> Result<Response, AuthError> {
    let url = reqwest::Url::parse(reference).map_err(|_| AuthError::Forbidden)?;
    if !matches!(url.scheme(), "http" | "https")
        || url.username() != ""
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err(AuthError::Forbidden);
    }
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(false)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|_| AuthError::Unavailable)?;
    let mut request = if method == Method::HEAD {
        client.head(url)
    } else {
        client.get(url)
    };
    if let Some(range) = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
    {
        request = request.header(reqwest::header::RANGE, range);
    }
    let upstream = request.send().await.map_err(|_| AuthError::Unavailable)?;
    if !upstream.status().is_success() && upstream.status() != reqwest::StatusCode::PARTIAL_CONTENT
    {
        return Err(AuthError::Unavailable);
    }
    let status =
        StatusCode::from_u16(upstream.status().as_u16()).map_err(|_| AuthError::Unavailable)?;
    let content_type = upstream
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_owned();
    let content_range = upstream
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let content_length = upstream
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let body =
        if method == Method::HEAD {
            Body::empty()
        } else {
            Body::from_stream(upstream.bytes_stream().map(|result| {
                result.map_err(|_| std::io::Error::other("remote STRM stream failed"))
            }))
        };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&content_type)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    response
        .headers_mut()
        .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Some(value) = content_range
        .as_deref()
        .and_then(|value| HeaderValue::from_str(value).ok())
    {
        response.headers_mut().insert(header::CONTENT_RANGE, value);
    }
    if let Some(value) = content_length
        .as_deref()
        .and_then(|value| HeaderValue::from_str(value).ok())
    {
        response.headers_mut().insert(header::CONTENT_LENGTH, value);
    }
    Ok(response)
}

async fn stream_version(
    State(state): State<AppState>,
    AxumPath(version_id): AxumPath<Uuid>,
    method: Method,
    Query(query): Query<StreamQuery>,
    headers: HeaderMap,
) -> Result<Response, AuthError> {
    let version = if let Some(token) = query.stream_token.as_deref() {
        stream_grant(&state.pool, version_id, token).await?
    } else {
        stream_from_user_auth(&state.pool, version_id, &headers, query.api_key.as_deref()).await?
    };
    if let Some(reference) = version.reference_uri.as_deref() {
        if let Some(suffix) = reference.strip_prefix("yunova-drive://") {
            let (connection_id, file_id) = suffix.split_once('/').ok_or(AuthError::Forbidden)?;
            let connection_id = Uuid::parse_str(connection_id).map_err(|_| AuthError::Forbidden)?;
            let server = auth::server(&state.pool).await?;
            return crate::cloud::stream_drive_file(
                &state.pool,
                server.id,
                connection_id,
                file_id,
                method,
                &headers,
            )
            .await;
        }
        let Some(suffix) = reference.strip_prefix("yunova-remote://") else {
            return stream_remote_reference(reference, method, &headers).await;
        };
        let connection_id = suffix
            .split('/')
            .next()
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or(AuthError::Forbidden)?;
        let remote_path = suffix
            .split_once('/')
            .map(|(_, path)| path)
            .ok_or(AuthError::Forbidden)?;
        if remote_path.len() > 4096
            || remote_path.chars().any(char::is_control)
            || remote_path.split('/').any(|segment| segment == "..")
        {
            return Err(AuthError::Forbidden);
        }
        let server = auth::server(&state.pool).await?;
        let (endpoint, credential_ciphertext): (String, Option<String>) = sqlx::query_as("SELECT c.endpoint,c.credential_ciphertext FROM media_versions v JOIN media_sources s ON s.id=v.source_id JOIN media_source_connections c ON c.id=s.connection_id AND c.server_id=s.server_id WHERE v.id=$1 AND s.server_id=$2 AND s.connection_id=$3 AND v.status='available' AND c.kind='webdav'")
            .bind(version_id).bind(server.id).bind(connection_id).fetch_optional(&state.pool).await.map_err(|_|AuthError::Unavailable)?.ok_or(AuthError::Forbidden)?;
        let mut url = reqwest::Url::parse(&endpoint).map_err(|_| AuthError::BadRequest)?;
        url.set_path(&format!(
            "{}/{}",
            url.path().trim_end_matches('/'),
            remote_path.trim_start_matches('/')
        ));
        let client = reqwest::Client::builder()
            .danger_accept_invalid_certs(false)
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|_| AuthError::Unavailable)?;
        let credential = crate::cloud::decrypt_credential_value(credential_ciphertext.as_deref())?;
        let mut request = if method == Method::HEAD {
            client.head(url)
        } else {
            client.get(url)
        };
        if let Some(credential) = credential {
            request = request.header(
                "Authorization",
                format!(
                    "Basic {}",
                    base64::engine::general_purpose::STANDARD.encode(credential.as_bytes())
                ),
            );
        }
        if let Some(range) = headers
            .get(header::RANGE)
            .and_then(|value| value.to_str().ok())
        {
            request = request.header(reqwest::header::RANGE, range);
        }
        let upstream = request.send().await.map_err(|_| AuthError::Unavailable)?;
        if !upstream.status().is_success()
            && upstream.status() != reqwest::StatusCode::PARTIAL_CONTENT
        {
            return Err(AuthError::Unavailable);
        }
        let status =
            StatusCode::from_u16(upstream.status().as_u16()).map_err(|_| AuthError::Unavailable)?;
        let content_type = upstream
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("application/octet-stream")
            .to_owned();
        let content_range = upstream
            .headers()
            .get(reqwest::header::CONTENT_RANGE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let content_length = upstream
            .headers()
            .get(reqwest::header::CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let body =
            if method == Method::HEAD {
                Body::empty()
            } else {
                Body::from_stream(upstream.bytes_stream().map(|result| {
                    result.map_err(|_| std::io::Error::other("remote stream failed"))
                }))
            };
        let mut proxied = Response::new(body);
        *proxied.status_mut() = status;
        proxied.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_str(&content_type)
                .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
        );
        proxied
            .headers_mut()
            .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        proxied
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        if let Some(value) = content_range
            .as_deref()
            .and_then(|value| HeaderValue::from_str(value).ok())
        {
            proxied.headers_mut().insert(header::CONTENT_RANGE, value);
        }
        if let Some(value) = content_length
            .as_deref()
            .and_then(|value| HeaderValue::from_str(value).ok())
        {
            proxied.headers_mut().insert(header::CONTENT_LENGTH, value);
        }
        return Ok(proxied);
    }
    let path = PathBuf::from(&version.canonical_root).join(&version.relative_path);
    let metadata = tokio::fs::symlink_metadata(&path)
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(AuthError::Forbidden);
    }
    let canonical = tokio::fs::canonicalize(&path)
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if !canonical.starts_with(&version.canonical_root) {
        return Err(AuthError::Forbidden);
    }
    let size = metadata.len();
    let (start, end, status) = match parse_range(&headers, size) {
        Ok(value) => value,
        Err(code) => {
            let mut response = Response::new(Body::empty());
            *response.status_mut() = code;
            if code == StatusCode::RANGE_NOT_SATISFIABLE {
                response.headers_mut().insert(
                    header::CONTENT_RANGE,
                    HeaderValue::from_str(&format!("bytes */{size}")).unwrap(),
                );
            }
            return Ok(response);
        }
    };
    let length = if size == 0 { 0 } else { end - start + 1 };
    let (sender, receiver) = mpsc::channel::<Result<Bytes, std::io::Error>>(2);
    if method != Method::HEAD && length > 0 {
        let mut file = File::open(&canonical)
            .await
            .map_err(|_| AuthError::Unavailable)?;
        file.seek(SeekFrom::Start(start))
            .await
            .map_err(|_| AuthError::Unavailable)?;
        tokio::spawn(async move {
            let mut remaining = length;
            let mut buffer = vec![0_u8; 256 * 1024];
            while remaining > 0 {
                let limit = remaining.min(buffer.len() as u64) as usize;
                let read = match file.read(&mut buffer[..limit]).await {
                    Ok(read) => read,
                    Err(error) => {
                        let _ = sender.send(Err(error)).await;
                        return;
                    }
                };
                if read == 0 {
                    let _ = sender
                        .send(Err(std::io::Error::new(
                            ErrorKind::UnexpectedEof,
                            "media file changed during transfer",
                        )))
                        .await;
                    return;
                }
                remaining -= read as u64;
                if sender
                    .send(Ok(Bytes::copy_from_slice(&buffer[..read])))
                    .await
                    .is_err()
                {
                    return;
                }
            }
        });
    }
    let mut response = Response::new(Body::from_stream(ReceiverStream::new(receiver)));
    *response.status_mut() = status;
    let h = response.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    h.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&length.to_string()).unwrap(),
    );
    if status == StatusCode::PARTIAL_CONTENT {
        h.insert(
            header::CONTENT_RANGE,
            HeaderValue::from_str(&format!("bytes {start}-{end}/{size}")).unwrap(),
        );
    }
    Ok(response)
}
