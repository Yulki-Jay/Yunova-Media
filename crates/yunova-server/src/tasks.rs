use std::time::Duration;

use serde_json::Value;
use sqlx::{FromRow, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow, PartialEq)]
pub struct Task {
    pub id: Uuid,
    pub kind: String,
    pub payload: Value,
    pub status: String,
    pub priority: i32,
    pub available_at: OffsetDateTime,
    pub attempts: i32,
    pub max_attempts: i32,
    pub lease_owner: Option<String>,
    pub lease_until: Option<OffsetDateTime>,
    pub last_error: Option<String>,
    pub dedupe_key: Option<String>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

#[derive(Debug, Clone, Copy)]
pub struct EnqueueOptions {
    pub priority: i32,
    pub max_attempts: i32,
    pub available_at: Option<OffsetDateTime>,
}

impl Default for EnqueueOptions {
    fn default() -> Self {
        Self {
            priority: 0,
            max_attempts: 3,
            available_at: None,
        }
    }
}

pub async fn enqueue(
    pool: &PgPool,
    kind: &str,
    payload: Value,
    dedupe_key: Option<&str>,
    options: EnqueueOptions,
) -> Result<Task, sqlx::Error> {
    let id = Uuid::new_v4();
    let available_at = options.available_at.unwrap_or_else(OffsetDateTime::now_utc);
    sqlx::query_as::<_, Task>(
        r#"
        INSERT INTO task_queue
            (id, kind, payload, priority, available_at, max_attempts, dedupe_key)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        ON CONFLICT (kind, dedupe_key) WHERE dedupe_key IS NOT NULL
        DO UPDATE SET id = task_queue.id
        RETURNING id, kind, payload, status, priority, available_at, attempts,
                  max_attempts, lease_owner, lease_until, last_error, dedupe_key,
                  created_at, updated_at
        "#,
    )
    .bind(id)
    .bind(kind)
    .bind(payload)
    .bind(options.priority)
    .bind(available_at)
    .bind(options.max_attempts)
    .bind(dedupe_key)
    .fetch_one(pool)
    .await
}

pub async fn claim(
    pool: &PgPool,
    worker: &str,
    lease_for: Duration,
) -> Result<Option<Task>, sqlx::Error> {
    let lease_for = time::Duration::try_from(lease_for)
        .map_err(|_| sqlx::Error::Protocol("lease duration is out of range".into()))?;
    let mut tx = pool.begin().await?;

    sqlx::query(
        r#"
        UPDATE task_queue
        SET status = CASE WHEN attempts >= max_attempts THEN 'failed' ELSE 'queued' END,
            lease_owner = NULL,
            lease_until = NULL,
            available_at = CASE WHEN attempts >= max_attempts THEN available_at ELSE CURRENT_TIMESTAMP END,
            last_error = COALESCE(last_error, 'lease expired'),
            updated_at = CURRENT_TIMESTAMP
        WHERE status = 'running' AND lease_until <= CURRENT_TIMESTAMP
        "#,
    )
    .execute(&mut *tx)
    .await?;

    let task = sqlx::query_as::<_, Task>(
        r#"
        SELECT id, kind, payload, status, priority, available_at, attempts,
               max_attempts, lease_owner, lease_until, last_error, dedupe_key,
               created_at, updated_at
        FROM task_queue
        WHERE status = 'queued' AND available_at <= CURRENT_TIMESTAMP
        ORDER BY priority DESC, available_at ASC, created_at ASC, id
        FOR UPDATE SKIP LOCKED
        LIMIT 1
        "#,
    )
    .fetch_optional(&mut *tx)
    .await?;

    let Some(task) = task else {
        tx.commit().await?;
        return Ok(None);
    };
    let task = sqlx::query_as::<_, Task>(
        r#"
        UPDATE task_queue
        SET status = 'running', lease_owner = $2,
            lease_until = CURRENT_TIMESTAMP + $3,
            attempts = attempts + 1, updated_at = CURRENT_TIMESTAMP
        WHERE id = $1
        RETURNING id, kind, payload, status, priority, available_at, attempts,
                  max_attempts, lease_owner, lease_until, last_error, dedupe_key,
                  created_at, updated_at
        "#,
    )
    .bind(task.id)
    .bind(worker)
    .bind(lease_for)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(task))
}

pub async fn claim_specific(
    pool: &PgPool,
    id: Uuid,
    worker: &str,
    lease_for: Duration,
) -> Result<bool, sqlx::Error> {
    let lease_for = time::Duration::try_from(lease_for)
        .map_err(|_| sqlx::Error::Protocol("lease duration is out of range".into()))?;
    let result = sqlx::query(
        r#"
        UPDATE task_queue
        SET status = 'running', lease_owner = $2,
            lease_until = CURRENT_TIMESTAMP + $3,
            attempts = attempts + 1, updated_at = CURRENT_TIMESTAMP
        WHERE id = $1 AND status = 'queued' AND available_at <= CURRENT_TIMESTAMP
        "#,
    )
    .bind(id)
    .bind(worker)
    .bind(lease_for)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn complete(pool: &PgPool, id: Uuid, worker: &str) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        r#"
        UPDATE task_queue
        SET status = 'succeeded', lease_owner = NULL, lease_until = NULL,
            updated_at = CURRENT_TIMESTAMP
        WHERE id = $1 AND status = 'running' AND lease_owner = $2
              AND lease_until > CURRENT_TIMESTAMP
        "#,
    )
    .bind(id)
    .bind(worker)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn fail(
    pool: &PgPool,
    id: Uuid,
    worker: &str,
    error: &str,
    retry_after: Duration,
) -> Result<bool, sqlx::Error> {
    let retry_after = time::Duration::try_from(retry_after)
        .map_err(|_| sqlx::Error::Protocol("retry duration is out of range".into()))?;
    let result = sqlx::query(
        r#"
        UPDATE task_queue
        SET status = CASE WHEN attempts >= max_attempts THEN 'failed' ELSE 'queued' END,
            available_at = CASE WHEN attempts >= max_attempts
                THEN available_at ELSE CURRENT_TIMESTAMP + $4 END,
            lease_owner = NULL, lease_until = NULL, last_error = $3,
            updated_at = CURRENT_TIMESTAMP
        WHERE id = $1 AND status = 'running' AND lease_owner = $2
              AND lease_until > CURRENT_TIMESTAMP
        "#,
    )
    .bind(id)
    .bind(worker)
    .bind(error)
    .bind(retry_after)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}
