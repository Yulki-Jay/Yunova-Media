//! PostgreSQL-backed durable task queue.
//!
//! Lease ownership is fenced by `(task_id, lease_owner, attempts)`.  The
//! attempt counter is deliberately part of every completion/failure update so
//! a late callback from an older lease cannot mutate a reclaimed task.
use std::time::Duration;

use serde_json::Value;
use sqlx::{Executor, FromRow, PgPool, Postgres};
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
    enqueue_with_executor(pool, kind, payload, dedupe_key, options).await
}

pub async fn enqueue_with_executor<'e, E>(
    executor: E,
    kind: &str,
    payload: Value,
    dedupe_key: Option<&str>,
    options: EnqueueOptions,
) -> Result<Task, sqlx::Error>
where
    E: Executor<'e, Database = Postgres>,
{
    sqlx::query_as::<_, Task>(
        r#"
        INSERT INTO task_queue
            (id, kind, payload, priority, available_at, max_attempts, dedupe_key)
        VALUES ($1, $2, $3, $4, COALESCE($5, CURRENT_TIMESTAMP), $6, $7)
        ON CONFLICT (kind, dedupe_key) WHERE dedupe_key IS NOT NULL
        DO UPDATE SET id = task_queue.id
        RETURNING id, kind, payload, status, priority, available_at, attempts,
                  max_attempts, lease_owner, lease_until, last_error, dedupe_key,
                  created_at, updated_at
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(kind)
    .bind(payload)
    .bind(options.priority)
    .bind(options.available_at)
    .bind(options.max_attempts)
    .bind(dedupe_key)
    .fetch_one(executor)
    .await
}

fn lease_duration(worker: &str, duration: Duration) -> Result<time::Duration, sqlx::Error> {
    if worker.is_empty()
        || worker.len() > 200
        || duration.is_zero()
        || duration > Duration::from_secs(3600)
    {
        return Err(sqlx::Error::Protocol(
            "invalid worker or lease duration".into(),
        ));
    }
    time::Duration::try_from(duration)
        .map_err(|_| sqlx::Error::Protocol("lease duration is out of range".into()))
}

/// Claim one ready task of `kind`, reclaiming expired attempts of that kind.
/// An empty kind retains the historical all-kinds queue API used by YM-004.
pub async fn claim_kind(
    pool: &PgPool,
    kind: &str,
    worker: &str,
    lease_for: Duration,
) -> Result<Option<Task>, sqlx::Error> {
    let lease_for = lease_duration(worker, lease_for)?;
    let mut tx = pool.begin().await?;

    sqlx::query(
        r#"
        WITH expired AS (
            SELECT id
            FROM task_queue
            WHERE status = 'running'
              AND lease_until <= clock_timestamp()
              AND ($1 = '' OR kind = $1)
            ORDER BY lease_until, id
            LIMIT 32
            FOR UPDATE SKIP LOCKED
        )
        UPDATE task_queue AS queue
        SET status = CASE WHEN queue.attempts >= queue.max_attempts
                          THEN 'failed' ELSE 'queued' END,
            lease_owner = NULL,
            lease_until = NULL,
            available_at = clock_timestamp(),
            last_error = COALESCE(queue.last_error, 'lease expired'),
            updated_at = clock_timestamp()
        FROM expired
        WHERE queue.id = expired.id
        "#,
    )
    .bind(kind)
    .execute(&mut *tx)
    .await?;

    let task = sqlx::query_as::<_, Task>(
        r#"
        WITH candidate AS (
            SELECT id
            FROM task_queue
            WHERE status = 'queued'
              AND attempts < max_attempts
              AND available_at <= clock_timestamp()
              AND ($1 = '' OR kind = $1)
            ORDER BY priority DESC, available_at, created_at, id
            LIMIT 1
            FOR UPDATE SKIP LOCKED
        )
        UPDATE task_queue AS queue
        SET status = 'running',
            lease_owner = $2,
            lease_until = clock_timestamp() + $3,
            attempts = queue.attempts + 1,
            updated_at = clock_timestamp()
        FROM candidate
        WHERE queue.id = candidate.id
        RETURNING queue.id, queue.kind, queue.payload, queue.status,
                  queue.priority, queue.available_at, queue.attempts,
                  queue.max_attempts, queue.lease_owner, queue.lease_until,
                  queue.last_error, queue.dedupe_key, queue.created_at,
                  queue.updated_at
        "#,
    )
    .bind(kind)
    .bind(worker)
    .bind(lease_for)
    .fetch_optional(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(task)
}

pub async fn claim(
    pool: &PgPool,
    worker: &str,
    lease_for: Duration,
) -> Result<Option<Task>, sqlx::Error> {
    claim_kind(pool, "", worker, lease_for).await
}

/// Retained for the YM-004 API; new code should claim by kind.
pub async fn claim_specific(
    pool: &PgPool,
    id: Uuid,
    worker: &str,
    lease_for: Duration,
) -> Result<bool, sqlx::Error> {
    let lease_for = lease_duration(worker, lease_for)?;
    let result = sqlx::query(
        r#"
        UPDATE task_queue
        SET status = 'running', lease_owner = $2,
            lease_until = clock_timestamp() + $3,
            attempts = attempts + 1, updated_at = clock_timestamp()
        WHERE id = $1 AND status = 'queued' AND available_at <= clock_timestamp()
        "#,
    )
    .bind(id)
    .bind(worker)
    .bind(lease_for)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn renew(
    pool: &PgPool,
    task: &Task,
    worker: &str,
    lease_for: Duration,
) -> Result<bool, sqlx::Error> {
    let lease_for = lease_duration(worker, lease_for)?;
    let result = sqlx::query(
        "UPDATE task_queue SET lease_until=clock_timestamp()+$4, updated_at=clock_timestamp() \
         WHERE id=$1 AND status='running' AND lease_owner=$2 AND attempts=$3 \
           AND lease_until>clock_timestamp()",
    )
    .bind(task.id)
    .bind(worker)
    .bind(task.attempts)
    .bind(lease_for)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn complete(pool: &PgPool, id: Uuid, worker: &str) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE task_queue SET status='succeeded', lease_owner=NULL, lease_until=NULL, updated_at=clock_timestamp() \
         WHERE id=$1 AND status='running' AND lease_owner=$2 AND lease_until>clock_timestamp()",
    )
    .bind(id)
    .bind(worker)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn complete_attempt<'e, E>(
    executor: E,
    id: Uuid,
    worker: &str,
    attempt: i32,
) -> Result<bool, sqlx::Error>
where
    E: Executor<'e, Database = Postgres>,
{
    let result = sqlx::query(
        "UPDATE task_queue SET status='succeeded', lease_owner=NULL, lease_until=NULL, updated_at=clock_timestamp() \
         WHERE id=$1 AND status='running' AND lease_owner=$2 AND attempts=$3 AND lease_until>clock_timestamp()",
    )
    .bind(id)
    .bind(worker)
    .bind(attempt)
    .execute(executor)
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
        "UPDATE task_queue SET status=CASE WHEN attempts>=max_attempts THEN 'failed' ELSE 'queued' END, \
         available_at=clock_timestamp()+$4, lease_owner=NULL, lease_until=NULL, last_error=$3, \
         updated_at=clock_timestamp() WHERE id=$1 AND status='running' AND lease_owner=$2 \
         AND lease_until>clock_timestamp()",
    )
    .bind(id)
    .bind(worker)
    .bind(error)
    .bind(retry_after)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn fail_attempt<'e, E>(
    executor: E,
    id: Uuid,
    worker: &str,
    attempt: i32,
    error: &str,
    retry_after: Duration,
) -> Result<bool, sqlx::Error>
where
    E: Executor<'e, Database = Postgres>,
{
    let retry_after = time::Duration::try_from(retry_after)
        .map_err(|_| sqlx::Error::Protocol("retry duration is out of range".into()))?;
    let result = sqlx::query(
        "UPDATE task_queue SET status=CASE WHEN attempts>=max_attempts THEN 'failed' ELSE 'queued' END, \
         available_at=clock_timestamp()+$5, lease_owner=NULL, lease_until=NULL, last_error=$4, \
         updated_at=clock_timestamp() WHERE id=$1 AND status='running' AND lease_owner=$2 \
         AND attempts=$3 AND lease_until>clock_timestamp()",
    )
    .bind(id)
    .bind(worker)
    .bind(attempt)
    .bind(error)
    .bind(retry_after)
    .execute(executor)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn release_attempt(
    pool: &PgPool,
    id: Uuid,
    worker: &str,
    attempt: i32,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE task_queue SET status='queued', available_at=clock_timestamp(), lease_owner=NULL, \
         lease_until=NULL, updated_at=clock_timestamp() WHERE id=$1 AND status='running' \
         AND lease_owner=$2 AND attempts=$3 AND lease_until>clock_timestamp()",
    )
    .bind(id)
    .bind(worker)
    .bind(attempt)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}
