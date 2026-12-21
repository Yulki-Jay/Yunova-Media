//! 自研本地媒体源与增量扫描 API；Emby 媒体路由仍需目标实例差分验证。
use std::{
    fs,
    path::{Component, Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path as AxumPath, Query, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{FromRow, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{AuthContext, AuthError},
    tasks::{self, EnqueueOptions},
};

const MAX_DEPTH: usize = 64;
const MAX_FILES: usize = 100_000;
const MAX_ROOT_BYTES: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MediaError {
    BadRequest,
    NotFound,
    Unavailable,
}

impl From<MediaError> for AuthError {
    fn from(error: MediaError) -> Self {
        match error {
            MediaError::BadRequest => AuthError::BadRequest,
            MediaError::NotFound => AuthError::Forbidden,
            MediaError::Unavailable => AuthError::Unavailable,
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
    status: String,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "PascalCase")]
struct ScanSummary {
    id: Uuid,
    source_id: Uuid,
    generation: i64,
    status: String,
    files_seen: i32,
    files_changed: i32,
    files_missing: i32,
    started_at: OffsetDateTime,
    finished_at: Option<OffsetDateTime>,
}

#[derive(Serialize, FromRow)]
#[serde(rename_all = "PascalCase")]
struct ItemSummary {
    id: Uuid,
    title: String,
    media_type: String,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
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
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct ScanAccepted {
    scan_id: Uuid,
    task_id: Uuid,
    status: &'static str,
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
    item: ItemSummary,
    versions: Vec<VersionSummary>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct SourceRow {
    id: Uuid,
    server_id: Uuid,
    canonical_root: String,
}

#[derive(Debug, Clone)]
struct FileObservation {
    relative_path: String,
    file_kind: &'static str,
    title: String,
    size_bytes: i64,
    mtime_ns: i64,
}

#[derive(Debug, Default)]
struct WalkResult {
    files: Vec<FileObservation>,
    complete: bool,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/v1/media/sources", post(add_source).get(list_sources))
        .route("/api/v1/media/sources/{id}/scan", post(start_scan))
        .route("/api/v1/media/items", get(list_items))
        .route("/api/v1/media/items/{id}", get(get_item))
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
           RETURNING id,root_path,canonical_root,status,created_at,updated_at"#,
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
    let sources: Vec<SourceSummary> = sqlx::query_as("SELECT id,root_path,canonical_root,status,created_at,updated_at FROM media_sources WHERE server_id=$1 ORDER BY created_at,id")
        .bind(context.server_id).fetch_all(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    Ok(response(sources, StatusCode::OK))
}

async fn start_scan(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let (run_id, _) = create_scan_run(&state.pool, context.server_id, id).await?;
    let key = format!("media-scan:{id}:{run_id}");
    let task = match tasks::enqueue(
        &state.pool,
        "media.scan",
        json!({"source_id":id,"run_id":run_id}),
        Some(&key),
        EnqueueOptions {
            priority: 10,
            ..Default::default()
        },
    )
    .await
    {
        Ok(task) => task,
        Err(_) => {
            finish_run(
                &state.pool,
                run_id,
                "failed",
                0,
                0,
                0,
                Some("queue_unavailable"),
            )
            .await
            .map_err(|_| AuthError::Unavailable)?;
            return Err(AuthError::Unavailable);
        }
    };
    let pool = state.pool.clone();
    tokio::spawn(async move {
        let worker = format!("media-scan-{run_id}");
        if !tasks::claim_specific(&pool, task.id, &worker, Duration::from_secs(600))
            .await
            .unwrap_or(false)
        {
            let _ = finish_run(&pool, run_id, "failed", 0, 0, 0, Some("task_unavailable")).await;
            return;
        }
        match scan_run(&pool, id, run_id).await {
            Ok(_) => {
                let _ = tasks::complete(&pool, task.id, &worker).await;
            }
            Err(_) => {
                let _ = finish_run(&pool, run_id, "failed", 0, 0, 0, Some("scan_failed")).await;
                let _ = tasks::fail(&pool, task.id, &worker, "scan_failed", Duration::ZERO).await;
            }
        }
    });
    Ok(response(
        ScanAccepted {
            scan_id: run_id,
            task_id: task.id,
            status: "queued",
        },
        StatusCode::ACCEPTED,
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
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM media_items i WHERE i.server_id=$1 AND ($2::text IS NULL OR i.title ILIKE $2) AND EXISTS (SELECT 1 FROM media_versions v JOIN media_sources s ON s.id=v.source_id WHERE v.item_id=i.id AND s.server_id=$1 AND v.status='available')")
        .bind(context.server_id).bind(&pattern).fetch_one(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    let items: Vec<ItemSummary> = sqlx::query_as("SELECT i.id,i.title,i.media_type,i.created_at,i.updated_at FROM media_items i WHERE i.server_id=$1 AND ($2::text IS NULL OR i.title ILIKE $2) AND EXISTS (SELECT 1 FROM media_versions v JOIN media_sources s ON s.id=v.source_id WHERE v.item_id=i.id AND s.server_id=$1 AND v.status='available') ORDER BY i.title,i.id LIMIT $3 OFFSET $4")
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

async fn get_item(
    State(state): State<AppState>,
    context: AuthContext,
    AxumPath(id): AxumPath<Uuid>,
) -> Result<Response, AuthError> {
    let item: ItemSummary = sqlx::query_as("SELECT id,title,media_type,created_at,updated_at FROM media_items WHERE id=$1 AND server_id=$2")
        .bind(id).bind(context.server_id).fetch_optional(&state.pool).await.map_err(|_| AuthError::Unavailable)?.ok_or(AuthError::Forbidden)?;
    let versions: Vec<VersionSummary> = sqlx::query_as("SELECT v.id,v.item_id,v.source_id,v.relative_path,v.file_kind,v.size_bytes,v.mtime_ns,v.status,v.probe_status,v.created_at,v.updated_at FROM media_versions v JOIN media_sources s ON s.id=v.source_id WHERE v.item_id=$1 AND s.server_id=$2 ORDER BY v.status,v.id")
        .bind(id).bind(context.server_id).fetch_all(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    Ok(response(ItemDetail { item, versions }, StatusCode::OK))
}

async fn create_scan_run(
    pool: &PgPool,
    server_id: Uuid,
    source_id: Uuid,
) -> Result<(Uuid, i64), AuthError> {
    let mut tx = pool.begin().await.map_err(|_| AuthError::Unavailable)?;
    let source: SourceRow = sqlx::query_as("SELECT id,server_id,canonical_root FROM media_sources WHERE id=$1 AND server_id=$2 FOR UPDATE")
        .bind(source_id).bind(server_id).fetch_optional(&mut *tx).await.map_err(|_| AuthError::Unavailable)?.ok_or(AuthError::Forbidden)?;
    let generation: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(generation),0)+1 FROM scan_runs WHERE source_id=$1",
    )
    .bind(source.id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let active: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM scan_runs WHERE source_id=$1 AND status='running')",
    )
    .bind(source.id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    if active {
        return Err(AuthError::RateLimited);
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO scan_runs(id,source_id,generation,status,root_snapshot) VALUES ($1,$2,$3,'running',$4)")
        .bind(id).bind(source.id).bind(generation).bind(source.canonical_root).execute(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok((id, generation))
}

async fn scan_run(pool: &PgPool, source_id: Uuid, run_id: Uuid) -> Result<ScanSummary, MediaError> {
    let source: SourceRow =
        sqlx::query_as("SELECT id,server_id,canonical_root FROM media_sources WHERE id=$1")
            .bind(source_id)
            .fetch_optional(pool)
            .await
            .map_err(|_| MediaError::Unavailable)?
            .ok_or(MediaError::NotFound)?;
    let root = PathBuf::from(&source.canonical_root);
    let initial = fs::canonicalize(&root).map_err(|_| MediaError::Unavailable)?;
    let walked = walk_files(&initial);
    let stable = fs::canonicalize(&root)
        .map(|value| value == initial)
        .unwrap_or(false);
    let complete = walked.complete && stable;
    let mut tx = pool.begin().await.map_err(|_| MediaError::Unavailable)?;
    let mut changed = 0i32;
    for file in &walked.files {
        let existing: Option<(Uuid,Option<Uuid>,i64,i64,String)> = sqlx::query_as("SELECT id,item_id,size_bytes,mtime_ns,status FROM media_versions WHERE source_id=$1 AND relative_path=$2")
            .bind(source_id).bind(&file.relative_path).fetch_optional(&mut *tx).await.map_err(|_| MediaError::Unavailable)?;
        let item_id = if file.file_kind == "video" {
            if let Some(item) = existing.as_ref().and_then(|row| row.1) {
                Some(item)
            } else {
                let item = Uuid::new_v4();
                sqlx::query("INSERT INTO media_items(id,server_id,title,media_type) VALUES ($1,$2,$3,'video')")
                    .bind(item)
                    .bind(source.server_id)
                    .bind(&file.title)
                    .execute(&mut *tx)
                    .await
                    .map_err(|_| MediaError::Unavailable)?;
                Some(item)
            }
        } else {
            existing.as_ref().and_then(|row| row.1)
        };
        if existing
            .as_ref()
            .map(|row| row.2 != file.size_bytes || row.3 != file.mtime_ns || row.4 != "available")
            .unwrap_or(true)
        {
            changed += 1;
        }
        sqlx::query(r#"INSERT INTO media_versions(id,item_id,source_id,relative_path,file_kind,size_bytes,mtime_ns,status,probe_status,last_seen_run_id)
            VALUES ($1,$2,$3,$4,$5,$6,$7,'available','unavailable',$8)
            ON CONFLICT(source_id,relative_path) DO UPDATE SET item_id=COALESCE(EXCLUDED.item_id,media_versions.item_id),file_kind=EXCLUDED.file_kind,size_bytes=EXCLUDED.size_bytes,mtime_ns=EXCLUDED.mtime_ns,status='available',last_seen_run_id=EXCLUDED.last_seen_run_id,updated_at=CURRENT_TIMESTAMP"#)
            .bind(Uuid::new_v4()).bind(item_id).bind(source_id).bind(&file.relative_path).bind(file.file_kind).bind(file.size_bytes).bind(file.mtime_ns).bind(run_id)
            .execute(&mut *tx).await.map_err(|_| MediaError::Unavailable)?;
    }
    let still_stable = fs::canonicalize(&root)
        .map(|value| value == initial)
        .unwrap_or(false);
    let complete = complete && still_stable;
    let missing = if complete {
        sqlx::query("UPDATE media_versions SET status='missing',updated_at=CURRENT_TIMESTAMP WHERE source_id=$1 AND (last_seen_run_id IS NULL OR last_seen_run_id <> $2) AND status <> 'missing'").bind(source_id).bind(run_id).execute(&mut *tx).await.map_err(|_| MediaError::Unavailable)?.rows_affected() as i32
    } else {
        0
    };
    let status = if complete { "succeeded" } else { "partial" };
    let result = sqlx::query_as("UPDATE scan_runs SET status=$2,files_seen=$3,files_changed=$4,files_missing=$5,finished_at=CURRENT_TIMESTAMP WHERE id=$1 RETURNING id,source_id,generation,status,files_seen,files_changed,files_missing,started_at,finished_at")
        .bind(run_id).bind(status).bind(walked.files.len() as i32).bind(changed).bind(missing).fetch_one(&mut *tx).await.map_err(|_| MediaError::Unavailable)?;
    sqlx::query("UPDATE media_sources SET status=$2,updated_at=CURRENT_TIMESTAMP WHERE id=$1")
        .bind(source_id)
        .bind(if complete { "online" } else { "error" })
        .execute(&mut *tx)
        .await
        .map_err(|_| MediaError::Unavailable)?;
    tx.commit().await.map_err(|_| MediaError::Unavailable)?;
    Ok(result)
}

async fn finish_run(
    pool: &PgPool,
    id: Uuid,
    status: &str,
    seen: i32,
    changed: i32,
    missing: i32,
    error: Option<&str>,
) -> Result<(), MediaError> {
    sqlx::query("UPDATE scan_runs SET status=$2,files_seen=$3,files_changed=$4,files_missing=$5,error_code=$6,finished_at=CURRENT_TIMESTAMP WHERE id=$1")
        .bind(id).bind(status).bind(seen).bind(changed).bind(missing).bind(error).execute(pool).await.map_err(|_| MediaError::Unavailable)?;
    Ok(())
}

fn walk_files(root: &Path) -> WalkResult {
    let mut result = WalkResult {
        complete: true,
        ..Default::default()
    };
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > MAX_DEPTH {
            result.complete = false;
            continue;
        }
        let entries = match fs::read_dir(&dir) {
            Ok(v) => v,
            Err(_) => {
                result.complete = false;
                continue;
            }
        };
        for entry in entries {
            if result.files.len() >= MAX_FILES {
                result.complete = false;
                break;
            }
            let entry = match entry {
                Ok(v) => v,
                Err(_) => {
                    result.complete = false;
                    continue;
                }
            };
            let path = entry.path();
            let meta = match fs::symlink_metadata(&path) {
                Ok(v) => v,
                Err(_) => {
                    result.complete = false;
                    continue;
                }
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push((path, depth + 1));
                continue;
            }
            if !meta.is_file() {
                continue;
            }
            let rel = match path.strip_prefix(root).ok().and_then(|v| v.to_str()) {
                Some(v) if !v.is_empty() => v.replace('\\', "/"),
                _ => {
                    result.complete = false;
                    continue;
                }
            };
            let ext = path
                .extension()
                .and_then(|v| v.to_str())
                .map(|v| v.to_ascii_lowercase());
            let kind = match ext.as_deref() {
                Some(
                    "mp4" | "mkv" | "avi" | "mov" | "m4v" | "webm" | "ts" | "m2ts" | "mpg" | "mpeg"
                    | "flv" | "wmv" | "3gp",
                ) => "video",
                Some("srt" | "ass" | "ssa" | "vtt") => "subtitle",
                _ => continue,
            };
            let title = path
                .file_stem()
                .and_then(|v| v.to_str())
                .map(str::to_owned)
                .unwrap_or_else(|| "Untitled".into());
            let mtime = meta
                .modified()
                .ok()
                .and_then(|v| v.duration_since(UNIX_EPOCH).ok())
                .map(|v| v.as_nanos().min(i64::MAX as u128) as i64)
                .unwrap_or(0);
            result.files.push(FileObservation {
                relative_path: rel,
                file_kind: kind,
                title,
                size_bytes: meta.len().min(i64::MAX as u64) as i64,
                mtime_ns: mtime,
            });
        }
    }
    result
}
