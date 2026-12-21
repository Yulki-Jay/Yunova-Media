//! Minimal direct-play session and HTTP Range transport for managed local files.
use std::{
    io::{ErrorKind, SeekFrom},
    path::PathBuf,
};

use axum::{
    Router,
    body::Body,
    extract::{Path as AxumPath, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use bytes::Bytes;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt},
    sync::mpsc,
};
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{AuthContext, AuthError},
};

#[derive(Debug, FromRow)]
struct VersionPath {
    item_id: Option<Uuid>,
    relative_path: String,
    canonical_root: String,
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
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/playback/sessions", post(start_session))
        .route(
            "/api/v1/playback/sessions/{id}/progress",
            post(report_progress),
        )
        .route("/api/v1/playback/sessions/{id}", post(stop_session))
        .route("/api/v1/playback/progress/{item_id}", get(get_progress))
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
    sqlx::query_as("SELECT v.item_id,v.relative_path,s.canonical_root FROM media_versions v JOIN media_sources s ON s.id=v.source_id WHERE v.id=$1 AND s.server_id=$2 AND v.status='available'")
        .bind(version_id).bind(context.server_id).fetch_optional(pool).await.map_err(|_|AuthError::Unavailable)?.ok_or(AuthError::Forbidden)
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
    let duration = body.duration_ms.unwrap_or(0);
    let result:SessionResponse=sqlx::query_as("INSERT INTO playback_sessions(id,server_id,user_id,device_id,item_id,version_id,duration_ms) VALUES($1,$2,$3,$4,$5,$6,$7) RETURNING id,item_id,version_id,state,position_ms,duration_ms,sequence")
        .bind(id).bind(context.server_id).bind(context.user_id).bind(context.device_id).bind(body.item_id).bind(body.version_id).bind(duration).fetch_one(&state.pool).await.map_err(|_|AuthError::Unavailable)?;
    Ok((StatusCode::CREATED, axum::Json(result)).into_response())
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
    let result: Option<SessionResponse> = sqlx::query_as("UPDATE playback_sessions SET position_ms=$4,duration_ms=COALESCE($5,duration_ms),state=$6,sequence=$7,last_reported_at=clock_timestamp(),ended_at=CASE WHEN $6 IN ('stopped','ended') THEN clock_timestamp() ELSE ended_at END WHERE id=$1 AND server_id=$2 AND user_id=$3 AND sequence<$7 RETURNING id,item_id,version_id,state,position_ms,duration_ms,sequence")
        .bind(id).bind(context.server_id).bind(context.user_id).bind(body.position_ms).bind(body.duration_ms).bind(&body.state).bind(body.sequence).fetch_optional(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
    let Some(result) = result else {
        return Err(AuthError::RateLimited);
    };
    sqlx::query("INSERT INTO playback_progress(server_id,user_id,item_id,version_id,position_ms,duration_ms,sequence,completed) VALUES($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT(server_id,user_id,item_id) DO UPDATE SET position_ms=EXCLUDED.position_ms,duration_ms=EXCLUDED.duration_ms,version_id=EXCLUDED.version_id,sequence=EXCLUDED.sequence,completed=EXCLUDED.completed,updated_at=clock_timestamp() WHERE playback_progress.sequence<EXCLUDED.sequence")
        .bind(context.server_id).bind(context.user_id).bind(result.item_id).bind(result.version_id).bind(result.position_ms).bind(result.duration_ms).bind(result.sequence).bind(result.state == "ended").execute(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok((StatusCode::OK, axum::Json(result)).into_response())
}

async fn get_progress(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(item_id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    let progress: Option<ProgressSummary> = sqlx::query_as("SELECT p.item_id,p.version_id,p.position_ms,p.duration_ms,p.sequence,p.completed FROM playback_progress p JOIN media_items i ON i.id=p.item_id AND i.server_id=p.server_id WHERE p.server_id=$1 AND p.user_id=$2 AND p.item_id=$3")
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

async fn stream_version(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(version_id): AxumPath<Uuid>,
    method: Method,
    headers: HeaderMap,
) -> Result<Response, AuthError> {
    let version = find_version(&state.pool, &context, version_id).await?;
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
