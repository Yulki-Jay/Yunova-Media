//! Persistent local-media scanner. HTTP handlers enqueue; this loop owns work.
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, UNIX_EPOCH},
};

use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool, Postgres, QueryBuilder};
use tokio::sync::{Semaphore, watch};
use uuid::Uuid;

use crate::{
    auth::AuthError,
    tasks::{self, EnqueueOptions, Task},
};

const MAX_DEPTH: usize = 64;
const MAX_FILES: usize = 100_000;
const BATCH_SIZE: usize = 128;
const LEASE: Duration = Duration::from_secs(600);
const RENEW_EVERY: Duration = Duration::from_secs(60);
const MAX_PARALLEL: usize = 2;

#[derive(Debug, Clone, FromRow)]
struct Source {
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
    strm_target: Option<String>,
}
#[derive(Debug, Default)]
struct WalkResult {
    files: Vec<FileObservation>,
    complete: bool,
}
#[derive(Debug, Clone)]
struct VersionUpsert {
    id: Uuid,
    item_id: Option<Uuid>,
    source_id: Uuid,
    relative_path: String,
    file_kind: &'static str,
    size_bytes: i64,
    mtime_ns: i64,
    run_id: Uuid,
    strm_target: Option<String>,
}
#[derive(Debug)]
struct WorkerError {
    retryable: bool,
    code: &'static str,
}

pub async fn run(pool: PgPool, mut shutdown: watch::Receiver<bool>) {
    let worker = format!("media-scan-{}", Uuid::new_v4());
    let permits = Arc::new(Semaphore::new(MAX_PARALLEL));
    loop {
        if *shutdown.borrow() {
            return;
        }
        match tasks::claim_kind(&pool, "media.scan", &worker, LEASE).await {
            Ok(Some(task)) => {
                let permit = tokio::select! { permit=permits.clone().acquire_owned()=>match permit{Ok(v)=>v,Err(_)=>return}, changed=shutdown.changed()=>{if changed.is_err()||*shutdown.borrow(){return} else {continue}} };
                if let Err(error) = process(&pool, &task, &worker, permit, shutdown.clone()).await
                    && error.retryable
                {
                    let run_id = task
                        .payload
                        .get("run_id")
                        .and_then(serde_json::Value::as_str)
                        .and_then(|value| Uuid::parse_str(value).ok());
                    let status = if error.code == "root_offline" {
                        "partial"
                    } else {
                        "failed"
                    };
                    let _ = fail_task(
                        &pool,
                        &task,
                        &worker,
                        run_id,
                        status,
                        error.code,
                        Duration::from_secs(5),
                    )
                    .await;
                }
            }
            Ok(None) | Err(_) => {
                tokio::select! {_ = tokio::time::sleep(Duration::from_millis(500))=>{},changed=shutdown.changed()=>if changed.is_err()||*shutdown.borrow(){return}}
            }
        }
    }
}

pub async fn enqueue(
    pool: &PgPool,
    server_id: Uuid,
    source_id: Uuid,
) -> Result<(Uuid, Uuid), AuthError> {
    let mut tx = pool.begin().await.map_err(|_| AuthError::Unavailable)?;
    let source:Source=sqlx::query_as("SELECT id,server_id,canonical_root FROM media_sources WHERE id=$1 AND server_id=$2 FOR UPDATE").bind(source_id).bind(server_id).fetch_optional(&mut *tx).await.map_err(|_|AuthError::Unavailable)?.ok_or(AuthError::Forbidden)?;
    let generation: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(generation),0)+1 FROM scan_runs WHERE source_id=$1",
    )
    .bind(source.id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let run_id = Uuid::new_v4();
    sqlx::query("INSERT INTO scan_runs(id,source_id,generation,status,root_snapshot) VALUES($1,$2,$3,'running',$4)").bind(run_id).bind(source.id).bind(generation).bind(&source.canonical_root).execute(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
    let task = tasks::enqueue_with_executor(
        &mut *tx,
        "media.scan",
        json!({"source_id":source.id,"run_id":run_id}),
        Some(&format!("media-scan:{}:{}", source.id, run_id)),
        EnqueueOptions {
            priority: 10,
            ..Default::default()
        },
    )
    .await
    .map_err(|_| AuthError::Unavailable)?;
    sqlx::query("UPDATE scan_runs SET task_id=$2 WHERE id=$1")
        .bind(run_id)
        .bind(task.id)
        .execute(&mut *tx)
        .await
        .map_err(|_| AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok((run_id, task.id))
}

async fn process(
    pool: &PgPool,
    task: &Task,
    worker: &str,
    permit: tokio::sync::OwnedSemaphorePermit,
    mut shutdown: watch::Receiver<bool>,
) -> Result<(), WorkerError> {
    let source_id = task
        .payload
        .get("source_id")
        .and_then(serde_json::Value::as_str)
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or(WorkerError {
            retryable: true,
            code: "invalid_payload",
        })?;
    let run_id = task
        .payload
        .get("run_id")
        .and_then(serde_json::Value::as_str)
        .and_then(|v| Uuid::parse_str(v).ok())
        .ok_or(WorkerError {
            retryable: true,
            code: "invalid_payload",
        })?;
    let source: Source =
        sqlx::query_as("SELECT id,server_id,canonical_root FROM media_sources WHERE id=$1")
            .bind(source_id)
            .fetch_optional(pool)
            .await
            .map_err(|_| WorkerError {
                retryable: true,
                code: "source_missing",
            })?
            .ok_or(WorkerError {
                retryable: true,
                code: "source_missing",
            })?;
    let root = verify_root(&source).map_err(|_| WorkerError {
        retryable: true,
        code: "root_offline",
    })?;
    let cancel = Arc::new(AtomicBool::new(false));
    let job_cancel = cancel.clone();
    let job_root = root.clone();
    let mut job = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        walk(&job_root, &job_cancel)
    });
    let mut renew = tokio::time::interval(RENEW_EVERY);
    renew.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    renew.tick().await;
    let walked = loop {
        tokio::select! {
            result=&mut job=>break result.map_err(|_|WorkerError{retryable:true,code:"scan_failed"})?,
            changed=shutdown.changed()=>{cancel.store(true,Ordering::Release);let _=(&mut job).await;let _=changed;let _=tasks::release_attempt(pool,task.id,worker,task.attempts).await;return Ok(())},
            _=renew.tick()=>if !tasks::renew(pool,task,worker,LEASE).await.unwrap_or(false){cancel.store(true,Ordering::Release);let _=(&mut job).await;return Err(WorkerError{retryable:false,code:"lease_lost"})},
        }
    };
    persist(pool, task, worker, &source, run_id, root, walked).await
}

fn verify_root(source: &Source) -> Result<PathBuf, ()> {
    let path = PathBuf::from(&source.canonical_root);
    let metadata = fs::symlink_metadata(&path).map_err(|_| ())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(());
    }
    let canonical = fs::canonicalize(&path).map_err(|_| ())?;
    if canonical != path {
        return Err(());
    }
    Ok(path)
}

fn walk(root: &Path, cancel: &AtomicBool) -> WalkResult {
    let mut result = WalkResult {
        complete: true,
        ..Default::default()
    };
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if cancel.load(Ordering::Acquire) {
            result.complete = false;
            break;
        }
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
            if cancel.load(Ordering::Acquire) {
                result.complete = false;
                break;
            }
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
            let metadata = match fs::symlink_metadata(&path) {
                Ok(v) => v,
                Err(_) => {
                    result.complete = false;
                    continue;
                }
            };
            if metadata.file_type().is_symlink() {
                continue;
            }
            let canonical = match fs::canonicalize(&path) {
                Ok(v) if v.starts_with(root) => v,
                _ => {
                    result.complete = false;
                    continue;
                }
            };
            if canonical != path {
                result.complete = false;
                continue;
            }
            if metadata.is_dir() {
                stack.push((path, depth + 1));
                continue;
            }
            if !metadata.is_file() {
                continue;
            }
            let relative_path = match path.strip_prefix(root).ok().and_then(Path::to_str) {
                Some(v) if !v.is_empty() => v.replace('\\', "/"),
                _ => {
                    result.complete = false;
                    continue;
                }
            };
            let ext = path
                .extension()
                .and_then(|v| v.to_str())
                .map(str::to_ascii_lowercase);
            let file_kind = match ext.as_deref() {
                Some(
                    "mp4" | "mkv" | "avi" | "mov" | "m4v" | "webm" | "ts" | "m2ts" | "mpg" | "mpeg"
                    | "flv" | "wmv" | "3gp" | "strm",
                ) => "video",
                Some("srt" | "ass" | "ssa" | "vtt") => "subtitle",
                _ => continue,
            };
            let strm_target = if file_kind == "strm" {
                match fs::read_to_string(&path) {
                    Ok(value) if value.len() <= 8192 => sanitize_strm_reference(&value),
                    _ => None,
                }
            } else {
                None
            };
            let title = path
                .file_stem()
                .and_then(|v| v.to_str())
                .unwrap_or("Untitled")
                .to_owned();
            let mtime_ns = metadata
                .modified()
                .ok()
                .and_then(|v| v.duration_since(UNIX_EPOCH).ok())
                .map(|v| v.as_nanos().min(i64::MAX as u128) as i64)
                .unwrap_or(0);
            result.files.push(FileObservation {
                relative_path,
                file_kind,
                title,
                size_bytes: metadata.len().min(i64::MAX as u64) as i64,
                mtime_ns,
                strm_target,
            });
        }
    }
    result
}

fn sanitize_strm_reference(value: &str) -> Option<String> {
    let value = value.trim();
    if value.is_empty() || value.len() > 8192 || value.chars().any(char::is_control) {
        return None;
    }
    if let Some((scheme, rest)) = value.split_once("://") {
        if scheme.is_empty()
            || !scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        {
            return None;
        }
        let authority = rest.split('/').next().unwrap_or_default();
        if authority.contains('@') {
            return None;
        }
    }
    Some(value.to_owned())
}

fn stable_item_id(source_id: Uuid, relative_path: &str) -> Uuid {
    let mut hasher = Sha256::new();
    hasher.update(source_id.as_bytes());
    hasher.update([0]);
    hasher.update(relative_path.as_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0_u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes)
}

async fn fail_task(
    pool: &PgPool,
    task: &Task,
    worker: &str,
    run_id: Option<Uuid>,
    status: &str,
    error_code: &str,
    retry_after: Duration,
) -> Result<(), sqlx::Error> {
    let Some(run_id) = run_id else {
        let _ = tasks::fail_attempt(
            pool,
            task.id,
            worker,
            task.attempts,
            error_code,
            retry_after,
        )
        .await?;
        return Ok(());
    };
    let mut tx = pool.begin().await?;
    let held: Option<(i32,)> = sqlx::query_as(
        "SELECT attempts FROM task_queue WHERE id=$1 AND status='running' AND lease_owner=$2 AND attempts=$3 AND lease_until>clock_timestamp() FOR UPDATE",
    )
    .bind(task.id)
    .bind(worker)
    .bind(task.attempts)
    .fetch_optional(&mut *tx)
    .await?;
    if held.is_none() {
        return Ok(());
    }
    sqlx::query(
        "UPDATE scan_runs SET status=$2,error_code=$3,finished_at=clock_timestamp() WHERE id=$1",
    )
    .bind(run_id)
    .bind(status)
    .bind(error_code)
    .execute(&mut *tx)
    .await?;
    if tasks::fail_attempt(
        &mut *tx,
        task.id,
        worker,
        task.attempts,
        error_code,
        retry_after,
    )
    .await?
    {
        tx.commit().await?;
    }
    Ok(())
}

async fn persist(
    pool: &PgPool,
    task: &Task,
    worker: &str,
    source: &Source,
    run_id: Uuid,
    root: PathBuf,
    walked: WalkResult,
) -> Result<(), WorkerError> {
    let existing=sqlx::query_as::<_,(String,Option<Uuid>,i64,i64,String)>("SELECT relative_path,item_id,size_bytes,mtime_ns,status FROM media_versions WHERE source_id=$1").bind(source.id).fetch_all(pool).await.map_err(|_|WorkerError{retryable:true,code:"media_read_failed"})?;
    let old: HashMap<_, _> = existing
        .into_iter()
        .map(|r| (r.0, (r.1, r.2, r.3, r.4)))
        .collect();
    let mut items = Vec::new();
    let mut versions = Vec::new();
    let mut changed = 0usize;
    for file in &walked.files {
        let item_id = if file.file_kind == "video" {
            if let Some(Some(id)) = old.get(&file.relative_path).map(|v| v.0) {
                Some(id)
            } else {
                let id = stable_item_id(source.id, &file.relative_path);
                items.push((id, file.title.clone()));
                Some(id)
            }
        } else {
            old.get(&file.relative_path).and_then(|v| v.0)
        };
        if old
            .get(&file.relative_path)
            .is_none_or(|v| v.1 != file.size_bytes || v.2 != file.mtime_ns || v.3 != "available")
        {
            changed += 1
        }
        versions.push(VersionUpsert {
            id: Uuid::new_v4(),
            item_id,
            source_id: source.id,
            relative_path: file.relative_path.clone(),
            file_kind: file.file_kind,
            size_bytes: file.size_bytes,
            mtime_ns: file.mtime_ns,
            run_id,
            strm_target: file.strm_target.clone(),
        });
    }
    for chunk in items.chunks(BATCH_SIZE) {
        let mut tx = pool.begin().await.map_err(|_| WorkerError {
            retryable: true,
            code: "media_write_failed",
        })?;
        if !fence(&mut tx, task, worker).await? {
            return Err(WorkerError {
                retryable: false,
                code: "lease_lost",
            });
        }
        let mut query = QueryBuilder::<Postgres>::new(
            "INSERT INTO media_items(id,server_id,title,media_type) ",
        );
        query.push_values(chunk, |mut row, value| {
            row.push_bind(value.0)
                .push_bind(source.server_id)
                .push_bind(&value.1)
                .push_bind("video");
        });
        query.push(" ON CONFLICT(id) DO NOTHING");
        if !fence(&mut tx, task, worker).await? {
            return Err(WorkerError {
                retryable: false,
                code: "lease_lost",
            });
        }
        query
            .build()
            .execute(&mut *tx)
            .await
            .map_err(|_| WorkerError {
                retryable: true,
                code: "media_write_failed",
            })?;
        tx.commit().await.map_err(|_| WorkerError {
            retryable: true,
            code: "media_write_failed",
        })?;
    }
    for chunk in versions.chunks(BATCH_SIZE) {
        let mut tx = pool.begin().await.map_err(|_| WorkerError {
            retryable: true,
            code: "media_write_failed",
        })?;
        if !fence(&mut tx, task, worker).await? {
            return Err(WorkerError {
                retryable: false,
                code: "lease_lost",
            });
        }
        let mut query = QueryBuilder::<Postgres>::new(
            "INSERT INTO media_versions(id,item_id,source_id,relative_path,file_kind,size_bytes,mtime_ns,status,probe_status,last_seen_run_id,reference_uri) ",
        );
        query.push_values(chunk, |mut row, value| {
            row.push_bind(value.id)
                .push_bind(value.item_id)
                .push_bind(value.source_id)
                .push_bind(&value.relative_path)
                .push_bind(value.file_kind)
                .push_bind(value.size_bytes)
                .push_bind(value.mtime_ns)
                .push_bind("available")
                .push_bind(if value.strm_target.is_some() {
                    "unavailable"
                } else {
                    "pending"
                })
                .push_bind(value.run_id)
                .push_bind(&value.strm_target);
        });
        query.push(" ON CONFLICT(source_id,relative_path) DO UPDATE SET item_id=COALESCE(EXCLUDED.item_id,media_versions.item_id),file_kind=EXCLUDED.file_kind,reference_uri=EXCLUDED.reference_uri,probe_status=CASE WHEN EXCLUDED.reference_uri IS NOT NULL THEN 'unavailable' WHEN EXCLUDED.size_bytes<>media_versions.size_bytes OR EXCLUDED.mtime_ns<>media_versions.mtime_ns THEN 'pending' ELSE media_versions.probe_status END,probe_json=CASE WHEN EXCLUDED.size_bytes<>media_versions.size_bytes OR EXCLUDED.mtime_ns<>media_versions.mtime_ns THEN NULL ELSE media_versions.probe_json END,duration_ms=CASE WHEN EXCLUDED.size_bytes<>media_versions.size_bytes OR EXCLUDED.mtime_ns<>media_versions.mtime_ns THEN NULL ELSE media_versions.duration_ms END,video_codec=CASE WHEN EXCLUDED.size_bytes<>media_versions.size_bytes OR EXCLUDED.mtime_ns<>media_versions.mtime_ns THEN NULL ELSE media_versions.video_codec END,audio_codec=CASE WHEN EXCLUDED.size_bytes<>media_versions.size_bytes OR EXCLUDED.mtime_ns<>media_versions.mtime_ns THEN NULL ELSE media_versions.audio_codec END,width=CASE WHEN EXCLUDED.size_bytes<>media_versions.size_bytes OR EXCLUDED.mtime_ns<>media_versions.mtime_ns THEN NULL ELSE media_versions.width END,height=CASE WHEN EXCLUDED.size_bytes<>media_versions.size_bytes OR EXCLUDED.mtime_ns<>media_versions.mtime_ns THEN NULL ELSE media_versions.height END,size_bytes=EXCLUDED.size_bytes,mtime_ns=EXCLUDED.mtime_ns,status='available',last_seen_run_id=EXCLUDED.last_seen_run_id,updated_at=clock_timestamp()");
        if !fence(&mut tx, task, worker).await? {
            return Err(WorkerError {
                retryable: false,
                code: "lease_lost",
            });
        }
        query
            .build()
            .execute(&mut *tx)
            .await
            .map_err(|_| WorkerError {
                retryable: true,
                code: "media_write_failed",
            })?;
        for version in chunk
            .iter()
            .filter(|version| version.file_kind == "video" && version.strm_target.is_none())
        {
            if old.get(&version.relative_path).is_none_or(|previous| {
                previous.1 != version.size_bytes || previous.2 != version.mtime_ns
            }) {
                tasks::enqueue_with_executor(
                    &mut *tx,
                    "media.probe",
                    serde_json::json!({"version_id": version.id, "size_bytes": version.size_bytes, "mtime_ns": version.mtime_ns, "strm_target": version.strm_target}),
                    Some(&format!(
                        "media-probe:{}:{}:{}:{}",
                        version.source_id,
                        version.relative_path,
                        version.size_bytes,
                        version.mtime_ns
                    )),
                    tasks::EnqueueOptions {
                        priority: 0,
                        ..Default::default()
                    },
                )
                .await
                .map_err(|_| WorkerError {
                    retryable: true,
                    code: "probe_enqueue_failed",
                })?;
            }
        }
        tx.commit().await.map_err(|_| WorkerError {
            retryable: true,
            code: "media_write_failed",
        })?;
    }
    let stable = verify_root(source).is_ok() && fs::canonicalize(&root).is_ok_and(|v| v == root);
    let complete = walked.complete && stable;
    if !complete {
        let mut tx = pool.begin().await.map_err(|_| WorkerError {
            retryable: true,
            code: "media_write_failed",
        })?;
        if !fence(&mut tx, task, worker).await? {
            return Err(WorkerError {
                retryable: false,
                code: "lease_lost",
            });
        }
        sqlx::query("UPDATE scan_runs SET status='partial',files_seen=$2,files_changed=$3,error_code='incomplete_scan',finished_at=clock_timestamp() WHERE id=$1")
            .bind(run_id).bind(walked.files.len() as i32).bind(changed as i32).execute(&mut *tx).await.map_err(|_| WorkerError { retryable: true, code: "media_write_failed" })?;
        if !tasks::complete_attempt(&mut *tx, task.id, worker, task.attempts)
            .await
            .map_err(|_| WorkerError {
                retryable: false,
                code: "lease_lost",
            })?
        {
            return Err(WorkerError {
                retryable: false,
                code: "lease_lost",
            });
        }
        tx.commit().await.map_err(|_| WorkerError {
            retryable: true,
            code: "media_write_failed",
        })?;
        return Ok(());
    }
    let mut tx = pool.begin().await.map_err(|_| WorkerError {
        retryable: true,
        code: "media_write_failed",
    })?;
    if !fence(&mut tx, task, worker).await? {
        return Err(WorkerError {
            retryable: false,
            code: "lease_lost",
        });
    }
    let missing = if complete {
        sqlx::query("UPDATE media_versions SET status='missing',updated_at=clock_timestamp() WHERE source_id=$1 AND last_seen_run_id IS DISTINCT FROM $2 AND status<>'missing'").bind(source.id).bind(run_id).execute(&mut *tx).await.map_err(|_|WorkerError{retryable:true,code:"media_write_failed"})?.rows_affected() as i32
    } else {
        0
    };
    sqlx::query("UPDATE scan_runs SET status=$2,files_seen=$3,files_changed=$4,files_missing=$5,error_code=$6,finished_at=clock_timestamp() WHERE id=$1").bind(run_id).bind(if complete{"succeeded"}else{"partial"}).bind(walked.files.len() as i32).bind(changed as i32).bind(missing).bind(if complete{None}else{Some("incomplete_scan")}).execute(&mut *tx).await.map_err(|_|WorkerError{retryable:true,code:"media_write_failed"})?;
    sqlx::query("UPDATE media_sources SET status=$2,updated_at=clock_timestamp() WHERE id=$1")
        .bind(source.id)
        .bind(if stable { "online" } else { "offline" })
        .execute(&mut *tx)
        .await
        .map_err(|_| WorkerError {
            retryable: true,
            code: "media_write_failed",
        })?;
    if !tasks::complete_attempt(&mut *tx, task.id, worker, task.attempts)
        .await
        .map_err(|_| WorkerError {
            retryable: false,
            code: "lease_lost",
        })?
    {
        return Err(WorkerError {
            retryable: false,
            code: "lease_lost",
        });
    }
    tx.commit().await.map_err(|_| WorkerError {
        retryable: true,
        code: "media_write_failed",
    })?;
    Ok(())
}

async fn fence(
    tx: &mut sqlx::Transaction<'_, Postgres>,
    task: &Task,
    worker: &str,
) -> Result<bool, WorkerError> {
    let current:Option<(i32,)>=sqlx::query_as("SELECT attempts FROM task_queue WHERE id=$1 AND status='running' AND lease_owner=$2 AND attempts=$3 AND lease_until>clock_timestamp() FOR UPDATE").bind(task.id).bind(worker).bind(task.attempts).fetch_optional(&mut **tx).await.map_err(|_|WorkerError{retryable:false,code:"lease_lost"})?;
    if current.is_none() {
        return Ok(false);
    }
    let updated=sqlx::query("UPDATE task_queue SET lease_until=clock_timestamp()+INTERVAL '10 minutes',updated_at=clock_timestamp() WHERE id=$1 AND attempts=$2").bind(task.id).bind(task.attempts).execute(&mut **tx).await.map_err(|_|WorkerError{retryable:false,code:"lease_lost"})?;
    Ok(updated.rows_affected() == 1)
}
