//! Periodically close abandoned playback sessions and revoke their media grants.
use std::time::Duration;

use sqlx::PgPool;
use tokio::sync::watch;

pub async fn run(pool: PgPool, mut shutdown: watch::Receiver<bool>) {
    let mut interval = tokio::time::interval(Duration::from_secs(60));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        if *shutdown.borrow() {
            return;
        }
        tokio::select! {
            _ = interval.tick() => {
                if let Err(error) = expire_idle_sessions(&pool, Duration::from_secs(30 * 60)).await {
                    tracing::warn!(error = %error, "播放会话回收暂时失败");
                }
            },
            changed = shutdown.changed() => if changed.is_err() || *shutdown.borrow() { return; },
        }
    }
}

pub async fn expire_idle_sessions(pool: &PgPool, idle_for: Duration) -> Result<u64, sqlx::Error> {
    let interval = time::Duration::try_from(idle_for)
        .map_err(|_| sqlx::Error::Protocol("idle duration is out of range".into()))?;
    let mut tx = pool.begin().await?;
    let result = sqlx::query(
        "WITH expired AS (\
            UPDATE playback_sessions SET state='stopped',ended_at=clock_timestamp(),last_reported_at=clock_timestamp() \
            WHERE state IN ('playing','paused') AND ended_at IS NULL AND last_reported_at < clock_timestamp()-$1 \
            RETURNING id\
        ) \
        UPDATE playback_stream_grants AS stream_grant SET revoked_at=clock_timestamp() \
        FROM expired WHERE stream_grant.session_id=expired.id AND stream_grant.revoked_at IS NULL",
    )
    .bind(interval)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(result.rows_affected())
}
