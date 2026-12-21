use std::time::Duration;

use serde_json::json;
use sqlx::{PgPool, postgres::PgPoolOptions};
use uuid::Uuid;
use yunova_server::{db, tasks};

async fn pool() -> PgPool {
    let url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL required");
    let pool = PgPoolOptions::new()
        .max_connections(8)
        .connect(&url)
        .await
        .expect("connect TEST_DATABASE_URL");
    let version: String = sqlx::query_scalar("SHOW server_version")
        .fetch_one(&pool)
        .await
        .expect("read PostgreSQL version");
    assert!(
        version.starts_with("18."),
        "需要 PostgreSQL 18，实际为 {version}"
    );
    db::migrate(&pool).await.expect("apply task migration");
    sqlx::query("DELETE FROM task_queue")
        .execute(&pool)
        .await
        .expect("clear dedicated test queue");
    pool
}

#[tokio::test]
#[ignore = "需要专用 PostgreSQL 18，设置 TEST_DATABASE_URL"]
async fn migration_enqueue_and_dedupe_are_persistent() {
    let pool = pool().await;
    let first = tasks::enqueue(
        &pool,
        "integration.dedupe",
        json!({"value": 1}),
        Some("same-key"),
        tasks::EnqueueOptions::default(),
    )
    .await
    .unwrap();
    let second = tasks::enqueue(
        &pool,
        "integration.dedupe",
        json!({"value": 2}),
        Some("same-key"),
        tasks::EnqueueOptions::default(),
    )
    .await
    .unwrap();
    assert_eq!(first.id, second.id);
    assert_eq!(second.payload, json!({"value": 1}));
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM task_queue")
            .fetch_one(&pool)
            .await
            .unwrap(),
        1
    );
    pool.close().await;
}

#[tokio::test]
#[ignore = "需要专用 PostgreSQL 18，设置 TEST_DATABASE_URL"]
async fn claim_complete_and_lease_loss_are_enforced() {
    let pool = pool().await;
    let task = tasks::enqueue(
        &pool,
        "integration.lease",
        json!({"secret": "never logged"}),
        None,
        tasks::EnqueueOptions::default(),
    )
    .await
    .unwrap();
    let claimed = tasks::claim(&pool, "worker-a", Duration::from_millis(80))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(claimed.id, task.id);
    assert!(!tasks::complete(&pool, task.id, "worker-b").await.unwrap());
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(!tasks::complete(&pool, task.id, "worker-a").await.unwrap());
    let reclaimed = tasks::claim(&pool, "worker-b", Duration::from_secs(10))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(reclaimed.id, task.id);
    assert!(tasks::complete(&pool, task.id, "worker-b").await.unwrap());
    pool.close().await;
}

#[tokio::test]
#[ignore = "需要专用 PostgreSQL 18，设置 TEST_DATABASE_URL"]
async fn fail_retries_then_becomes_failed() {
    let pool = pool().await;
    let task = tasks::enqueue(
        &pool,
        "integration.retry",
        json!({}),
        None,
        tasks::EnqueueOptions {
            max_attempts: 2,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    tasks::claim(&pool, "worker", Duration::from_secs(10))
        .await
        .unwrap()
        .unwrap();
    assert!(
        tasks::fail(&pool, task.id, "worker", "first failure", Duration::ZERO)
            .await
            .unwrap()
    );
    let retry = tasks::claim(&pool, "worker", Duration::from_secs(10))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(retry.attempts, 2);
    assert!(
        tasks::fail(&pool, task.id, "worker", "final failure", Duration::ZERO)
            .await
            .unwrap()
    );
    assert!(
        tasks::claim(&pool, "worker", Duration::from_secs(10))
            .await
            .unwrap()
            .is_none()
    );
    let status: String = sqlx::query_scalar("SELECT status FROM task_queue WHERE id = $1")
        .bind(task.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(status, "failed");
    pool.close().await;
}

#[tokio::test]
#[ignore = "需要专用 PostgreSQL 18，设置 TEST_DATABASE_URL"]
async fn claim_kind_and_attempt_fencing_prevent_stale_completion() {
    let pool = pool().await;
    let first = tasks::enqueue(
        &pool,
        "media.scan",
        json!({"run_id":"one"}),
        None,
        tasks::EnqueueOptions::default(),
    )
    .await
    .unwrap();
    tasks::enqueue(
        &pool,
        "other.kind",
        json!({}),
        None,
        tasks::EnqueueOptions::default(),
    )
    .await
    .unwrap();
    let claimed = tasks::claim_kind(
        &pool,
        "media.scan",
        "same-worker",
        Duration::from_millis(80),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(claimed.id, first.id);
    assert_eq!(claimed.attempts, 1);
    tokio::time::sleep(Duration::from_millis(150)).await;
    let reclaimed = tasks::claim_kind(&pool, "media.scan", "same-worker", Duration::from_secs(10))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(reclaimed.id, first.id);
    assert_eq!(reclaimed.attempts, 2);
    assert!(
        !tasks::complete_attempt(&pool, first.id, "same-worker", 1)
            .await
            .unwrap()
    );
    assert!(
        tasks::complete_attempt(&pool, first.id, "same-worker", 2)
            .await
            .unwrap()
    );
    let other = tasks::claim_kind(&pool, "media.scan", "same-worker", Duration::from_secs(10))
        .await
        .unwrap();
    assert!(other.is_none(), "media worker must not claim other kinds");
    pool.close().await;
}

#[tokio::test]
#[ignore = "需要专用 PostgreSQL 18，设置 TEST_DATABASE_URL"]
async fn concurrent_claim_returns_each_task_once() {
    let pool = pool().await;
    for index in 0..4 {
        tasks::enqueue(
            &pool,
            "integration.concurrent",
            json!({"index": index}),
            Some(&format!("key-{index}")),
            tasks::EnqueueOptions::default(),
        )
        .await
        .unwrap();
    }
    let (left, right) = tokio::join!(
        tasks::claim(&pool, "worker-left", Duration::from_secs(10)),
        tasks::claim(&pool, "worker-right", Duration::from_secs(10)),
    );
    let left = left.unwrap().unwrap();
    let right = right.unwrap().unwrap();
    assert_ne!(left.id, right.id);
    assert_ne!(left.id, Uuid::nil());
    pool.close().await;
}
