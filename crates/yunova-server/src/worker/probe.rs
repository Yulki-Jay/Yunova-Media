//! Probe available media versions and persist bounded FFprobe summaries.
use std::path::PathBuf;

use serde_json::Value;
use sqlx::PgPool;
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::sync::watch;
use uuid::Uuid;

use crate::metadata;

static PROBE_LIMIT: Semaphore = Semaphore::const_new(2);
const MAX_JSON_BYTES: usize = 1024 * 1024;

pub async fn run(pool: PgPool, mut shutdown: watch::Receiver<bool>) {
    loop {
        if *shutdown.borrow() {
            return;
        }
        match process_pending(&pool).await {
            Ok(0) | Err(_) => tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(2)) => {},
                changed = shutdown.changed() => if changed.is_err() || *shutdown.borrow() { return; },
            },
            Ok(_) => tokio::task::yield_now().await,
        }
    }
}

pub async fn process_pending(pool: &PgPool) -> Result<u64, sqlx::Error> {
    let worker = format!("media-probe-{}", Uuid::new_v4());
    let mut completed = 0;
    for _ in 0..2 {
        let task = match crate::tasks::claim_kind(
            pool,
            "media.probe",
            &worker,
            std::time::Duration::from_secs(120),
        )
        .await?
        {
            Some(task) => task,
            None => break,
        };
        let Some(version_id) = task
            .payload
            .get("version_id")
            .and_then(serde_json::Value::as_str)
            .and_then(|v| Uuid::parse_str(v).ok())
        else {
            let _ = crate::tasks::fail_attempt(
                pool,
                task.id,
                &worker,
                task.attempts,
                "invalid_payload",
                Duration::from_secs(5),
            )
            .await?;
            continue;
        };
        let expected_size = task
            .payload
            .get("size_bytes")
            .and_then(serde_json::Value::as_i64)
            .ok_or_else(|| sqlx::Error::Protocol("invalid probe size".into()))?;
        let expected_mtime = task
            .payload
            .get("mtime_ns")
            .and_then(serde_json::Value::as_i64)
            .ok_or_else(|| sqlx::Error::Protocol("invalid probe mtime".into()))?;
        let row:Option<(String,String,i64,i64)>=sqlx::query_as("SELECT v.relative_path,s.canonical_root,v.size_bytes,v.mtime_ns FROM media_versions v JOIN media_sources s ON s.id=v.source_id WHERE v.id=$1 AND v.status='available' AND v.file_kind='video'").bind(version_id).fetch_optional(pool).await?;
        let Some((relative, root, actual_size, actual_mtime)) = row else {
            let _ = crate::tasks::complete_attempt(pool, task.id, &worker, task.attempts).await?;
            continue;
        };
        if actual_size != expected_size || actual_mtime != expected_mtime {
            let _ = crate::tasks::complete_attempt(pool, task.id, &worker, task.attempts).await?;
            continue;
        }
        let permit = PROBE_LIMIT
            .acquire()
            .await
            .map_err(|_| sqlx::Error::PoolClosed)?;
        let strm_target = task
            .payload
            .get("strm_target")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty());
        let result = if strm_target.is_some() {
            Err("strm_reference")
        } else {
            let path = PathBuf::from(root).join(relative);
            metadata::probe(&path).await
        };
        drop(permit);
        match result {
            Ok(probe) => {
                let mut value = serde_json::to_value(&probe)
                    .map_err(|_| sqlx::Error::Protocol("invalid probe result".into()))?;
                if value.to_string().len() > MAX_JSON_BYTES {
                    value = Value::Null;
                }
                let mut tx = pool.begin().await?;
                let fenced=sqlx::query_scalar::<_,i32>("SELECT 1 FROM task_queue WHERE id=$1 AND lease_owner=$2 AND attempts=$3 AND status='running' AND lease_until>clock_timestamp() FOR UPDATE").bind(task.id).bind(&worker).bind(task.attempts).fetch_optional(&mut *tx).await?.is_some();
                if fenced {
                    sqlx::query("UPDATE media_versions SET probe_status='available',probe_json=$2,duration_ms=$3,video_codec=$4,audio_codec=$5,width=$6,height=$7,updated_at=clock_timestamp() WHERE id=$1 AND status='available' AND size_bytes=$8 AND mtime_ns=$9")
                        .bind(version_id).bind(value).bind(probe.duration_ms()).bind(probe.video_codec()).bind(probe.audio_codec()).bind(probe.dimensions().map(|v|v.0)).bind(probe.dimensions().map(|v|v.1)).bind(expected_size).bind(expected_mtime).execute(&mut *tx).await?;
                    let _ =
                        crate::tasks::complete_attempt(&mut *tx, task.id, &worker, task.attempts)
                            .await?;
                    tx.commit().await?;
                }
            }
            Err(code) => {
                let status = if matches!(
                    code,
                    "probe_unavailable" | "media_path_unavailable" | "media_path_invalid"
                ) {
                    "unavailable"
                } else {
                    "failed"
                };
                let mut tx = pool.begin().await?;
                let fenced=sqlx::query_scalar::<_,i32>("SELECT 1 FROM task_queue WHERE id=$1 AND lease_owner=$2 AND attempts=$3 AND status='running' AND lease_until>clock_timestamp() FOR UPDATE").bind(task.id).bind(&worker).bind(task.attempts).fetch_optional(&mut *tx).await?.is_some();
                if fenced {
                    sqlx::query("UPDATE media_versions SET probe_status=$2,updated_at=clock_timestamp() WHERE id=$1 AND status='available'").bind(version_id).bind(status).execute(&mut *tx).await?;
                    let _ = crate::tasks::fail_attempt(
                        &mut *tx,
                        task.id,
                        &worker,
                        task.attempts,
                        code,
                        std::time::Duration::from_secs(30),
                    )
                    .await?;
                    tx.commit().await?;
                }
            }
        }
        completed += 1;
    }
    Ok(completed)
}

#[cfg(test)]
mod tests {
    #[test]
    fn max_probe_json_is_bounded() {
        assert_eq!(super::MAX_JSON_BYTES, 1024 * 1024);
    }
}
