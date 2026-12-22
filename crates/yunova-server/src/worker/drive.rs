//! Periodic durable dispatcher for Google Drive incremental synchronization.
use crate::tasks;
use sqlx::PgPool;
use std::time::Duration;
use tokio::sync::watch;
use uuid::Uuid;

const POLL: Duration = Duration::from_secs(30);
const LEASE: Duration = Duration::from_secs(600);

pub async fn run(pool: PgPool, mut shutdown: watch::Receiver<bool>) {
    let worker = format!("drive-sync-{}", Uuid::new_v4());
    loop {
        if *shutdown.borrow() {
            return;
        }
        match tasks::claim_kind(&pool, "media.drive.sync", &worker, LEASE).await {
            Ok(Some(task)) => {
                let result = crate::cloud::sync_drive_task(&pool, &task, &worker).await;
                if let Err(error) = result {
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
            Ok(None) => {
                tokio::select! { _ = tokio::time::sleep(POLL)=>{}, changed=shutdown.changed()=>if changed.is_err()||*shutdown.borrow(){return} }
            }
            Err(_) => {
                tokio::select! { _ = tokio::time::sleep(POLL)=>{}, changed=shutdown.changed()=>if changed.is_err()||*shutdown.borrow(){return} }
            }
        }
    }
}
