//! Durable metadata normalization and conservative local title enrichment.
use crate::tasks;
use sqlx::PgPool;
use std::time::Duration;
use tokio::sync::watch;
use uuid::Uuid;

const LEASE: Duration = Duration::from_secs(300);
const POLL: Duration = Duration::from_secs(5);

pub async fn run(pool: PgPool, mut shutdown: watch::Receiver<bool>) {
    let worker = format!("media-metadata-{}", Uuid::new_v4());
    loop {
        if *shutdown.borrow() {
            return;
        }
        match tasks::claim_kind(&pool, "media.metadata", &worker, LEASE).await {
            Ok(Some(task)) => {
                if let Err(error) = process(&pool, &task, &worker).await {
                    let _ = tasks::fail_attempt(
                        &pool,
                        task.id,
                        &worker,
                        task.attempts,
                        error,
                        Duration::from_secs(30),
                    )
                    .await;
                }
            }
            Ok(None) | Err(_) => tokio::select! {
                _ = tokio::time::sleep(POLL)=>{}, changed=shutdown.changed()=>if changed.is_err()||*shutdown.borrow(){return}
            },
        }
    }
}

async fn process(pool: &PgPool, task: &tasks::Task, worker: &str) -> Result<(), &'static str> {
    let item_id = task
        .payload
        .get("item_id")
        .and_then(serde_json::Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
        .ok_or("metadata_invalid_payload")?;
    let title: String = sqlx::query_scalar("SELECT title FROM media_items WHERE id=$1")
        .bind(item_id)
        .fetch_optional(pool)
        .await
        .map_err(|_| "metadata_read_failed")?
        .ok_or("metadata_missing")?;
    let normalized: String = title
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|value| value.is_alphanumeric())
        .collect();
    let release_year = title
        .split(|value: char| !value.is_ascii_digit())
        .find_map(|part| {
            (part.len() == 4)
                .then(|| part.parse::<i32>().ok())
                .flatten()
        })
        .filter(|year| (1800..=3000).contains(year));
    let mut tx = pool.begin().await.map_err(|_| "metadata_begin_failed")?;
    let fenced: Option<i32> = sqlx::query_scalar("SELECT 1 FROM task_queue WHERE id=$1 AND lease_owner=$2 AND attempts=$3 AND status='running' AND lease_until>clock_timestamp() FOR UPDATE").bind(task.id).bind(worker).bind(task.attempts).fetch_optional(&mut *tx).await.map_err(|_|"metadata_lease_lost")?;
    if fenced.is_none() {
        return Err("metadata_lease_lost");
    }
    sqlx::query("UPDATE media_items SET normalized_title=CASE WHEN metadata_locked THEN normalized_title ELSE $2 END,release_year=CASE WHEN metadata_locked THEN release_year ELSE COALESCE(release_year,$3) END,metadata_source=CASE WHEN metadata_locked THEN metadata_source ELSE 'filename' END,updated_at=clock_timestamp() WHERE id=$1").bind(item_id).bind(normalized).bind(release_year).execute(&mut *tx).await.map_err(|_|"metadata_write_failed")?;
    if !tasks::complete_attempt(&mut *tx, task.id, worker, task.attempts)
        .await
        .map_err(|_| "metadata_complete_failed")?
    {
        return Err("metadata_lease_lost");
    }
    tx.commit().await.map_err(|_| "metadata_commit_failed")?;
    Ok(())
}
