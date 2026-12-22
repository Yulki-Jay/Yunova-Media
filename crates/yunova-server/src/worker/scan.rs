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

use base64::Engine as _;
use quick_xml::{events::Event, reader::Reader};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgPool, Postgres, QueryBuilder};
use tokio::sync::{Semaphore, watch};
use tokio_stream::StreamExt;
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
    connection_id: Option<Uuid>,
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
    let source:Source=sqlx::query_as("SELECT id,server_id,canonical_root,connection_id FROM media_sources WHERE id=$1 AND server_id=$2 FOR UPDATE").bind(source_id).bind(server_id).fetch_optional(&mut *tx).await.map_err(|_|AuthError::Unavailable)?.ok_or(AuthError::Forbidden)?;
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
    let source: Source = sqlx::query_as(
        "SELECT id,server_id,canonical_root,connection_id FROM media_sources WHERE id=$1",
    )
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
    if source.connection_id.is_some() {
        return process_remote(pool, task, worker, &source, run_id, shutdown).await;
    }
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

async fn process_remote(
    pool: &PgPool,
    task: &Task,
    worker: &str,
    source: &Source,
    run_id: Uuid,
    mut shutdown: watch::Receiver<bool>,
) -> Result<(), WorkerError> {
    let connection_id = source.connection_id.ok_or(WorkerError {
        retryable: false,
        code: "connection_missing",
    })?;
    let row: Option<(String, Option<String>)> = sqlx::query_as("SELECT endpoint,credential_ciphertext FROM media_source_connections WHERE id=$1 AND server_id=$2 AND kind='webdav'")
        .bind(connection_id).bind(source.server_id).fetch_optional(pool).await
        .map_err(|_| WorkerError { retryable: true, code: "connection_read_failed" })?;
    let Some((endpoint, credential_ciphertext)) = row else {
        return Err(WorkerError {
            retryable: true,
            code: "connection_offline",
        });
    };
    let credential = crate::cloud::decrypt_credential_value(credential_ciphertext.as_deref())
        .map_err(|_| WorkerError {
            retryable: true,
            code: "credential_unavailable",
        })?;
    let remote_base = endpoint.trim_end_matches('/').to_owned();
    let mount_path = source
        .canonical_root
        .strip_prefix("webdav://")
        .and_then(|tail| tail.split_once('/').map(|(_, path)| path))
        .unwrap_or_default()
        .trim_matches('/')
        .to_owned();
    let mut pending = vec![mount_path.clone()];
    let mut observations = Vec::new();
    let http = reqwest::Client::builder()
        .danger_accept_invalid_certs(false)
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| WorkerError {
            retryable: true,
            code: "client_unavailable",
        })?;
    let mut pages_seen = std::collections::HashSet::new();
    while let Some(path) = pending.pop() {
        if !pages_seen.insert(path.clone()) {
            continue;
        }
        if *shutdown.borrow() {
            return Err(WorkerError {
                retryable: false,
                code: "shutdown",
            });
        }
        if observations.len() >= MAX_FILES || pages_seen.len() >= MAX_FILES {
            return Err(WorkerError {
                retryable: true,
                code: "remote_file_limit",
            });
        }
        let mut url = reqwest::Url::parse(&remote_base).map_err(|_| WorkerError {
            retryable: false,
            code: "invalid_endpoint",
        })?;
        if !path.is_empty() {
            url.set_path(&format!(
                "{}/{}",
                url.path().trim_end_matches('/'),
                path.trim_start_matches('/')
            ));
        }
        let mut request = http
            .request(
                reqwest::Method::from_bytes(b"PROPFIND").map_err(|_| WorkerError {
                    retryable: false,
                    code: "invalid_method",
                })?,
                url,
            )
            .header("Depth", "1")
            .header("Content-Length", "0");
        if let Some(value) = credential.as_deref() {
            request = request.header(
                "Authorization",
                format!(
                    "Basic {}",
                    base64::engine::general_purpose::STANDARD.encode(value.as_bytes())
                ),
            );
        }
        let response = tokio::select! {
            changed = shutdown.changed() => { let _ = changed; let _ = tasks::release_attempt(pool, task.id, worker, task.attempts).await; return Ok(()); }
            response = request.send() => response.map_err(|_| WorkerError { retryable: true, code: "remote_unavailable" })?,
        };
        if !tasks::renew(pool, task, worker, LEASE)
            .await
            .unwrap_or(false)
        {
            return Err(WorkerError {
                retryable: false,
                code: "lease_lost",
            });
        }
        if !response.status().is_success() && response.status().as_u16() != 207 {
            return Err(WorkerError {
                retryable: true,
                code: "remote_http_error",
            });
        }
        let mut body = Vec::new();
        let mut stream = response.bytes_stream();
        while let Some(chunk) = tokio::select! {
            changed = shutdown.changed() => { let _ = changed; let _ = tasks::release_attempt(pool, task.id, worker, task.attempts).await; return Ok(()); }
            chunk = stream.next() => chunk,
        } {
            let chunk = chunk.map_err(|_| WorkerError {
                retryable: true,
                code: "remote_body_error",
            })?;
            if body.len().saturating_add(chunk.len()) > 1024 * 1024 {
                return Err(WorkerError {
                    retryable: true,
                    code: "remote_body_too_large",
                });
            }
            body.extend_from_slice(&chunk);
        }
        let remote_entries = scan_remote_hrefs(&body).map_err(|code| WorkerError {
            retryable: true,
            code,
        })?;
        if remote_entries.len() >= 1000 {
            return Err(WorkerError {
                retryable: true,
                code: "remote_directory_limit",
            });
        }
        for remote_entry in remote_entries {
            let href = remote_entry.href;
            let remote_size = remote_entry.size_bytes;
            let remote_mtime = remote_entry.mtime_ns;
            let href_url = reqwest::Url::parse(&href)
                .or_else(|_| reqwest::Url::parse(&remote_base).and_then(|base| base.join(&href)))
                .map_err(|_| WorkerError {
                    retryable: true,
                    code: "invalid_remote_href",
                })?;
            let base_url = reqwest::Url::parse(&remote_base).map_err(|_| WorkerError {
                retryable: false,
                code: "invalid_endpoint",
            })?;
            if href_url.scheme() != base_url.scheme()
                || href_url.host_str() != base_url.host_str()
                || href_url.port_or_known_default() != base_url.port_or_known_default()
                || href_url.username() != ""
                || href_url.password().is_some()
            {
                return Err(WorkerError {
                    retryable: true,
                    code: "remote_href_outside_origin",
                });
            }
            let base_path = base_url.path().trim_end_matches('/');
            let full_path = href_url.path().trim_end_matches('/');
            let Some(endpoint_relative) = full_path.strip_prefix(base_path) else {
                return Err(WorkerError {
                    retryable: true,
                    code: "remote_href_outside_mount",
                });
            };
            let endpoint_relative = endpoint_relative.trim_matches('/');
            let relative = if mount_path.is_empty() {
                endpoint_relative
            } else {
                let Some(relative) = endpoint_relative.strip_prefix(mount_path.trim_matches('/'))
                else {
                    return Err(WorkerError {
                        retryable: true,
                        code: "remote_href_outside_mount",
                    });
                };
                relative.trim_matches('/')
            };
            if relative.is_empty() {
                continue;
            }
            if remote_entry.collection || href.ends_with('/') {
                let depth = relative.split('/').count();
                if depth > MAX_DEPTH {
                    return Err(WorkerError {
                        retryable: true,
                        code: "remote_depth_limit",
                    });
                }
                pending.push(endpoint_relative.to_owned());
                continue;
            }
            let name = relative.rsplit('/').next().unwrap_or(relative);
            let extension = name
                .rsplit_once('.')
                .map(|(_, ext)| ext.to_ascii_lowercase());
            let file_kind = match extension.as_deref() {
                Some(
                    "mp4" | "mkv" | "avi" | "mov" | "m4v" | "webm" | "ts" | "m2ts" | "mpg" | "mpeg"
                    | "flv" | "wmv" | "3gp",
                ) => "video",
                Some("srt" | "ass" | "ssa" | "vtt") => "subtitle",
                _ => continue,
            };
            let size_bytes = remote_size;
            let mtime_ns = remote_mtime;
            observations.push((
                relative.to_owned(),
                file_kind,
                name.rsplit_once('.')
                    .map(|(stem, _)| stem)
                    .unwrap_or(name)
                    .to_owned(),
                size_bytes,
                mtime_ns,
            ));
        }
    }
    let existing: HashMap<String, (Option<Uuid>, i64, i64)> = sqlx::query_as::<
        _,
        (String, Option<Uuid>, i64, i64),
    >(
        "SELECT relative_path,item_id,size_bytes,mtime_ns FROM media_versions WHERE source_id=$1",
    )
    .bind(source.id)
    .fetch_all(pool)
    .await
    .map_err(|_| WorkerError {
        retryable: true,
        code: "media_read_failed",
    })?
    .into_iter()
    .map(|(path, item, size, mtime)| (path, (item, size, mtime)))
    .collect();
    let mut changed = 0_i32;
    let mut seen = std::collections::HashSet::new();
    for batch in observations.chunks(BATCH_SIZE) {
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
        for (path, file_kind, title, size, mtime) in batch {
            seen.insert(path.clone());
            let item_id = existing
                .get(path)
                .and_then(|row| row.0)
                .or_else(|| (*file_kind == "video").then(|| stable_item_id(source.id, path)));
            if *file_kind == "video" && existing.get(path).and_then(|row| row.0).is_none() {
                sqlx::query("INSERT INTO media_items(id,server_id,title,media_type,normalized_title,metadata_source) VALUES($1,$2,$3,'video',$4,'filename') ON CONFLICT(id) DO UPDATE SET title=EXCLUDED.title,normalized_title=COALESCE(media_items.normalized_title,EXCLUDED.normalized_title),updated_at=clock_timestamp()")
                    .bind(item_id).bind(source.server_id).bind(title).bind(title.chars().flat_map(char::to_lowercase).filter(|value|value.is_alphanumeric()).collect::<String>()).execute(&mut *tx).await.map_err(|_|WorkerError{retryable:true,code:"media_write_failed"})?;
            }
            let id = Uuid::new_v4();
            let reference_uri = if *file_kind == "video" {
                let remote_path = if mount_path.is_empty() {
                    path.clone()
                } else {
                    format!("{mount_path}/{path}")
                };
                Some(format!("yunova-remote://{}/{}", connection_id, remote_path))
            } else {
                None
            };
            sqlx::query("INSERT INTO media_versions(id,item_id,source_id,relative_path,file_kind,size_bytes,mtime_ns,status,probe_status,last_seen_run_id,reference_uri) VALUES($1,$2,$3,$4,$5,$6,$7,'available',CASE WHEN $8::text IS NULL THEN 'pending' ELSE 'unavailable' END,$9,$8) ON CONFLICT(source_id,relative_path) DO UPDATE SET item_id=COALESCE(EXCLUDED.item_id,media_versions.item_id),file_kind=EXCLUDED.file_kind,probe_status=CASE WHEN EXCLUDED.size_bytes<>media_versions.size_bytes OR EXCLUDED.mtime_ns<>media_versions.mtime_ns THEN CASE WHEN EXCLUDED.reference_uri IS NULL THEN 'pending' ELSE 'unavailable' END ELSE media_versions.probe_status END,probe_json=CASE WHEN EXCLUDED.size_bytes<>media_versions.size_bytes OR EXCLUDED.mtime_ns<>media_versions.mtime_ns THEN NULL ELSE media_versions.probe_json END,duration_ms=CASE WHEN EXCLUDED.size_bytes<>media_versions.size_bytes OR EXCLUDED.mtime_ns<>media_versions.mtime_ns THEN NULL ELSE media_versions.duration_ms END,video_codec=CASE WHEN EXCLUDED.size_bytes<>media_versions.size_bytes OR EXCLUDED.mtime_ns<>media_versions.mtime_ns THEN NULL ELSE media_versions.video_codec END,audio_codec=CASE WHEN EXCLUDED.size_bytes<>media_versions.size_bytes OR EXCLUDED.mtime_ns<>media_versions.mtime_ns THEN NULL ELSE media_versions.audio_codec END,width=CASE WHEN EXCLUDED.size_bytes<>media_versions.size_bytes OR EXCLUDED.mtime_ns<>media_versions.mtime_ns THEN NULL ELSE media_versions.width END,height=CASE WHEN EXCLUDED.size_bytes<>media_versions.size_bytes OR EXCLUDED.mtime_ns<>media_versions.mtime_ns THEN NULL ELSE media_versions.height END,size_bytes=EXCLUDED.size_bytes,mtime_ns=EXCLUDED.mtime_ns,status='available',last_seen_run_id=EXCLUDED.last_seen_run_id,reference_uri=EXCLUDED.reference_uri,updated_at=clock_timestamp()")
                .bind(id).bind(item_id).bind(source.id).bind(path).bind(file_kind).bind(size).bind(mtime).bind(reference_uri).bind(run_id)
                .execute(&mut *tx).await.map_err(|_|WorkerError{retryable:true,code:"media_write_failed"})?;
            if existing
                .get(path)
                .is_none_or(|row| row.1 != *size || row.2 != *mtime)
            {
                changed += 1;
            }
        }
        tx.commit().await.map_err(|_| WorkerError {
            retryable: true,
            code: "media_write_failed",
        })?;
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
    let missing=sqlx::query("UPDATE media_versions SET status='missing',updated_at=clock_timestamp() WHERE source_id=$1 AND last_seen_run_id IS DISTINCT FROM $2 AND status<>'missing'")
        .bind(source.id).bind(run_id).execute(&mut *tx).await.map_err(|_|WorkerError{retryable:true,code:"media_write_failed"})?.rows_affected() as i32;
    sqlx::query("UPDATE scan_runs SET status='succeeded',files_seen=$2,files_changed=$3,files_missing=$4,finished_at=clock_timestamp() WHERE id=$1")
        .bind(run_id).bind(seen.len() as i32).bind(changed).bind(missing).execute(&mut *tx).await.map_err(|_|WorkerError{retryable:true,code:"media_write_failed"})?;
    sqlx::query(
        "UPDATE media_sources SET status='online',updated_at=clock_timestamp() WHERE id=$1",
    )
    .bind(source.id)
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

#[derive(Debug, Clone)]
struct RemoteObservation {
    href: String,
    size_bytes: i64,
    mtime_ns: i64,
    collection: bool,
}

fn scan_remote_hrefs(body: &[u8]) -> Result<Vec<RemoteObservation>, &'static str> {
    let mut reader = Reader::from_reader(body);
    reader.config_mut().trim_text(true);
    reader.config_mut().check_end_names = true;
    let mut buffer = Vec::new();
    let mut values = Vec::new();
    let mut current: Option<RemoteObservation> = None;
    let mut field: Option<&'static str> = None;
    let mut response_depth = 0_u32;
    loop {
        let event = match reader.read_event_into(&mut buffer) {
            Ok(event) => event,
            Err(_) => return Err("remote_xml_invalid"),
        };
        match event {
            Event::Start(tag) => {
                let local = tag.local_name().as_ref().to_ascii_lowercase();
                if local == "response" {
                    response_depth = response_depth.saturating_add(1);
                    if response_depth == 1 {
                        current = Some(RemoteObservation {
                            href: String::new(),
                            size_bytes: 0,
                            mtime_ns: 0,
                            collection: false,
                        });
                    }
                } else if response_depth == 1
                    && matches!(
                        local.as_str(),
                        "href" | "getcontentlength" | "getlastmodified" | "resourcetype"
                    )
                {
                    field = Some(match local.as_str() {
                        "href" => "href",
                        "getcontentlength" => "size",
                        "getlastmodified" => "mtime",
                        _ => "resource",
                    });
                } else if response_depth == 1 && local == "collection" {
                    if let Some(current) = current.as_mut() {
                        current.collection = true;
                    }
                }
            }
            Event::Empty(tag) => {
                let local = tag.local_name().as_ref().to_ascii_lowercase();
                if response_depth == 1 && local == "collection" {
                    if let Some(current) = current.as_mut() {
                        current.collection = true;
                    }
                }
            }
            Event::Text(text) => {
                if let (Some(current), Some(active_field)) = (current.as_mut(), field) {
                    let value = text
                        .xml_content(quick_xml::XmlVersion::Implicit1_0)
                        .into_owned();
                    match active_field {
                        "href" => current.href = value,
                        "size" => {
                            current.size_bytes = value
                                .parse()
                                .ok()
                                .filter(|size: &i64| *size >= 0)
                                .unwrap_or(0)
                        }
                        "mtime" => {
                            current.mtime_ns = time::OffsetDateTime::parse(
                                &value,
                                &time::format_description::well_known::Rfc2822,
                            )
                            .ok()
                            .map(|date| {
                                date.unix_timestamp_nanos().clamp(0, i64::MAX as i128) as i64
                            })
                            .unwrap_or(0)
                        }
                        _ => {}
                    }
                    field = None;
                }
            }
            Event::End(tag) => {
                let local = tag.local_name().as_ref().to_ascii_lowercase();
                if local == "response" && response_depth == 1 {
                    if let Some(current) = current.take() {
                        if !current.href.is_empty() {
                            values.push(current);
                        }
                    }
                    response_depth = 0;
                } else if response_depth == 1 {
                    field = None;
                }
            }
            Event::DocType(_) => return Err("remote_dtd_rejected"),
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
        if values.len() >= 1000 {
            break;
        }
    }
    if values.is_empty() {
        return Err("remote_xml_no_responses");
    }
    Ok(values)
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
    let url = reqwest::Url::parse(value).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || url.username() != ""
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return None;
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
    sqlx::query("UPDATE media_sources SET status=CASE WHEN $2='root_offline' OR $2 LIKE 'remote_%' OR $2='connection_offline' THEN 'offline' ELSE status END,updated_at=clock_timestamp() WHERE id=(SELECT source_id FROM scan_runs WHERE id=$1)")
        .bind(run_id).bind(error_code).execute(&mut *tx).await?;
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
            let subtitle_base = file
                .relative_path
                .rsplit_once('.')
                .map(|(stem, _)| stem)
                .unwrap_or(&file.relative_path);
            walked
                .files
                .iter()
                .filter(|candidate| candidate.file_kind == "video")
                .find_map(|candidate| {
                    let video_base = candidate
                        .relative_path
                        .rsplit_once('.')
                        .map(|(stem, _)| stem)
                        .unwrap_or(&candidate.relative_path);
                    if subtitle_base == video_base
                        || subtitle_base.starts_with(&format!("{video_base}."))
                    {
                        old.get(&candidate.relative_path).and_then(|value| value.0)
                    } else {
                        None
                    }
                })
                .or_else(|| old.get(&file.relative_path).and_then(|value| value.0))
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
            "INSERT INTO media_items(id,server_id,title,media_type,normalized_title,metadata_source) ",
        );
        query.push_values(chunk, |mut row, value| {
            row.push_bind(value.0)
                .push_bind(source.server_id)
                .push_bind(&value.1)
                .push_bind("video")
                .push_bind(
                    value
                        .1
                        .chars()
                        .flat_map(char::to_lowercase)
                        .filter(|value| value.is_alphanumeric())
                        .collect::<String>(),
                )
                .push_bind("filename");
        });
        query.push(" ON CONFLICT(id) DO UPDATE SET normalized_title=COALESCE(media_items.normalized_title,EXCLUDED.normalized_title),metadata_source=COALESCE(media_items.metadata_source,EXCLUDED.metadata_source),updated_at=clock_timestamp()");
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
        for value in chunk {
            tasks::enqueue_with_executor(
                &mut *tx,
                "media.metadata",
                serde_json::json!({"item_id": value.0}),
                Some(&format!("media-metadata:{}", value.0)),
                tasks::EnqueueOptions {
                    priority: 0,
                    ..Default::default()
                },
            )
            .await
            .map_err(|_| WorkerError {
                retryable: true,
                code: "metadata_enqueue_failed",
            })?;
        }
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
