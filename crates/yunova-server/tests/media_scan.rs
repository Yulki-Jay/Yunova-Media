use std::{fs, time::Duration};

use axum::{body::Body, http::Request};
use serde_json::Value;
use sqlx::{PgPool, postgres::PgPoolOptions};
use tokio::sync::watch;
use tower::ServiceExt;
use uuid::Uuid;
use yunova_server::{AppState, auth, db, router, worker};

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
        .unwrap();
    assert!(
        version.starts_with("18."),
        "需要 PostgreSQL 18，实际为 {version}"
    );
    db::migrate(&pool).await.expect("apply media migration");
    sqlx::query("TRUNCATE media_sources, media_items, scan_runs CASCADE")
        .execute(&pool)
        .await
        .expect("clear media fixtures");
    pool
}

async fn response_json(response: axum::response::Response) -> Value {
    let bytes = axum::body::to_bytes(response.into_body(), 32 * 1024)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

async fn http(
    app: &axum::Router,
    method: &str,
    path: &str,
    token: &str,
    body: Option<Value>,
) -> (axum::http::StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("X-Emby-Token", token)
        .header("content-type", "application/json");
    let body = body
        .map(|value| Body::from(value.to_string()))
        .unwrap_or_else(Body::empty);
    let response = app
        .clone()
        .oneshot(request.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    (status, response_json(response).await)
}

async fn start_worker(pool: &PgPool) -> (watch::Sender<bool>, tokio::task::JoinHandle<()>) {
    let (stop_tx, stop_rx) = watch::channel(false);
    let handle = tokio::spawn(worker::scan::run(pool.clone(), stop_rx));
    (stop_tx, handle)
}

async fn admin(pool: &PgPool) -> (Uuid, String) {
    let password = "media-admin-password-123";
    let password_hash = tokio::task::spawn_blocking(move || {
        use argon2::{Argon2, PasswordHasher, password_hash::SaltString};
        use uuid::Uuid;
        let salt = SaltString::encode_b64(Uuid::new_v4().as_bytes()).unwrap();
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .unwrap()
            .to_string()
    })
    .await
    .unwrap();
    let user_id = Uuid::new_v4();
    let server = auth::server(pool).await.unwrap();
    sqlx::query("INSERT INTO users(id,server_id,name,password_hash,is_admin,is_hidden) VALUES ($1,$2,$3,$4,TRUE,FALSE)")
        .bind(user_id)
        .bind(server.id)
        .bind(format!("media-admin-{user_id}"))
        .bind(password_hash)
        .execute(pool)
        .await
        .unwrap();
    let login = auth::login(
        pool,
        server.id,
        auth::AuthMetadata {
            client: Some("media-test".into()),
            device: Some("media-test-device".into()),
            device_id: Some(format!("media-test-{}", Uuid::new_v4())),
            version: Some("test".into()),
            ..Default::default()
        },
        auth::LoginRequest {
            username: format!("media-admin-{user_id}"),
            password: "media-admin-password-123".into(),
        },
    )
    .await
    .unwrap();
    (user_id, login.access_token)
}

#[tokio::test]
#[ignore = "需要专用 PostgreSQL 18，设置 TEST_DATABASE_URL"]
async fn local_scan_is_incremental_and_does_not_follow_symlinks() {
    let pool = pool().await;
    let (_admin, token) = admin(&pool).await;
    let root = std::env::temp_dir().join(format!("yunova-media-fixture-{}", Uuid::new_v4()));
    fs::create_dir_all(root.join("nested")).unwrap();
    fs::write(root.join("Movie.mp4"), b"not a real movie").unwrap();
    fs::write(
        root.join("nested").join("captions.srt"),
        b"1\n00:00:00,000 --> 00:00:01,000\nTest",
    )
    .unwrap();
    let outside = root.with_file_name(format!("yunova-outside-{}", Uuid::new_v4()));
    fs::write(&outside, b"outside").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, root.join("nested").join("escape.mp4")).unwrap();

    let app = router(AppState {
        pool: pool.clone(),
        health_timeout: Duration::from_millis(200),
    });
    let probe_path = std::env::var("TEST_FFPROBE_PATH").ok();
    if let Some(path) = probe_path.as_ref() {
        unsafe {
            std::env::set_var("YUNOVA_FFPROBE", path);
        }
    }
    let (worker_stop, worker_handle) = start_worker(&pool).await;
    let (status, source) = http(
        &app,
        "POST",
        "/api/v1/media/sources",
        &token,
        Some(serde_json::json!({"RootPath": root})),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::OK, "{source}");
    let source_id = source["Id"].as_str().unwrap().to_owned();
    let (status, scan) = http(
        &app,
        "POST",
        &format!("/api/v1/media/sources/{source_id}/scan"),
        &token,
        None,
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED, "{scan}");
    let run_id = scan["ScanId"].as_str().unwrap();
    for _ in 0..100 {
        let state: String = sqlx::query_scalar("SELECT status FROM scan_runs WHERE id=$1")
            .bind(Uuid::parse_str(run_id).unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
        if state == "succeeded" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    let count = loop {
        let count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM media_versions WHERE source_id=$1")
                .bind(Uuid::parse_str(&source_id).unwrap())
                .fetch_one(&pool)
                .await
                .unwrap();
        if count == 2 {
            break count;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    };
    assert_eq!(count, 2, "视频和字幕入库，symlink 不入库");
    let titles: Vec<String> = sqlx::query_scalar("SELECT title FROM media_items ORDER BY title")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(titles, vec!["Movie"]);
    let item_id: Uuid = sqlx::query_scalar("SELECT id FROM media_items WHERE server_id=(SELECT id FROM servers WHERE singleton=TRUE) AND title='Movie'")
        .fetch_one(&pool).await.unwrap();
    let (detail_status, detail) = http(
        &app,
        "GET",
        &format!("/api/v1/media/items/{item_id}"),
        &token,
        None,
    )
    .await;
    assert_eq!(detail_status, axum::http::StatusCode::OK, "{detail}");
    assert_eq!(detail["Item"]["Id"], item_id.to_string());
    assert_eq!(detail["Versions"].as_array().unwrap().len(), 1);
    assert!(detail["Versions"].as_array().unwrap().iter().any(|version| version["FileKind"] == "video" && version["RelativePath"] == "Movie.mp4"));
    let unlinked_subtitles: i64 = sqlx::query_scalar("SELECT count(*) FROM media_versions WHERE source_id=$1 AND file_kind='subtitle' AND item_id IS NULL")
        .bind(Uuid::parse_str(&source_id).unwrap()).fetch_one(&pool).await.unwrap();
    assert_eq!(
        unlinked_subtitles, 1,
        "subtitle is indexed but not guessed onto a movie item"
    );
    let (collection_status, collection) = http(&app, "POST", "/api/v1/media/collections", &token, Some(serde_json::json!({"Name":"未看电影","Definition":{"unwatchedOnly":true,"excludeTitle":"排除"}}))).await;
    assert_eq!(
        collection_status,
        axum::http::StatusCode::CREATED,
        "{collection}"
    );
    let collection_id = collection["Id"].as_str().unwrap();
    let (items_status, collection_items) = http(
        &app,
        "GET",
        &format!("/api/v1/media/collections/{collection_id}/items?Limit=10"),
        &token,
        None,
    )
    .await;
    assert_eq!(
        items_status,
        axum::http::StatusCode::OK,
        "{collection_items}"
    );
    assert_eq!(collection_items.as_array().unwrap().len(), 1);
    let (collections_status, collections) =
        http(&app, "GET", "/api/v1/media/collections", &token, None).await;
    assert_eq!(
        collections_status,
        axum::http::StatusCode::OK,
        "{collections}"
    );
    assert_eq!(collections.as_array().unwrap().len(), 1);
    let probe_queued: i64 = sqlx::query_scalar("SELECT count(*) FROM task_queue WHERE kind='media.probe' AND status IN ('queued','running')")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(
        probe_queued, 1,
        "video scan atomically queues a durable probe task"
    );
    let probe_status: String = sqlx::query_scalar(
        "SELECT probe_status FROM media_versions WHERE source_id=$1 AND file_kind='video'",
    )
    .bind(Uuid::parse_str(&source_id).unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(
        matches!(
            probe_status.as_str(),
            "pending" | "unavailable" | "failed" | "available"
        ),
        "probe must report a recognized status: {probe_status}"
    );

    fs::remove_file(root.join("Movie.mp4")).unwrap();
    let (status, scan) = http(
        &app,
        "POST",
        &format!("/api/v1/media/sources/{source_id}/scan"),
        &token,
        None,
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::ACCEPTED, "{scan}");
    let run_id = Uuid::parse_str(scan["ScanId"].as_str().unwrap()).unwrap();
    for _ in 0..100 {
        let state: String = sqlx::query_scalar("SELECT status FROM scan_runs WHERE id=$1")
            .bind(run_id)
            .fetch_one(&pool)
            .await
            .unwrap();
        if state == "succeeded" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    let missing: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM media_versions WHERE source_id=$1 AND status='missing'",
    )
    .bind(Uuid::parse_str(&source_id).unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(missing, 1);
    fs::remove_dir_all(&root).unwrap();
    fs::remove_file(outside).unwrap();
    let _ = worker_stop.send(true);
    worker_handle.await.unwrap();
    if probe_path.is_some() {
        unsafe {
            std::env::remove_var("YUNOVA_FFPROBE");
        }
    }
    pool.close().await;
}

#[tokio::test]
#[ignore = "需要专用 PostgreSQL 18，设置 TEST_DATABASE_URL"]
async fn offline_source_does_not_mark_missing() {
    let pool = pool().await;
    let (_admin, token) = admin(&pool).await;
    let root = std::env::temp_dir().join(format!("yunova-media-offline-{}", Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("Keep.mp4"), b"fixture").unwrap();
    let app = router(AppState {
        pool: pool.clone(),
        health_timeout: Duration::from_millis(200),
    });
    let (worker_stop, worker_handle) = start_worker(&pool).await;
    let (_, source) = http(
        &app,
        "POST",
        "/api/v1/media/sources",
        &token,
        Some(serde_json::json!({"RootPath": root})),
    )
    .await;
    let source_id = source["Id"].as_str().unwrap().to_owned();
    let (_, scan) = http(
        &app,
        "POST",
        &format!("/api/v1/media/sources/{source_id}/scan"),
        &token,
        None,
    )
    .await;
    let run_id = Uuid::parse_str(scan["ScanId"].as_str().unwrap()).unwrap();
    for _ in 0..100 {
        if sqlx::query_scalar::<_, String>("SELECT status FROM scan_runs WHERE id=$1")
            .bind(run_id)
            .fetch_one(&pool)
            .await
            .unwrap()
            == "succeeded"
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    fs::remove_dir_all(&root).unwrap();
    let (_, scan) = http(
        &app,
        "POST",
        &format!("/api/v1/media/sources/{source_id}/scan"),
        &token,
        None,
    )
    .await;
    let run_id = Uuid::parse_str(scan["ScanId"].as_str().unwrap()).unwrap();
    for _ in 0..100 {
        let state = sqlx::query_scalar::<_, String>("SELECT status FROM scan_runs WHERE id=$1")
            .bind(run_id)
            .fetch_one(&pool)
            .await
            .unwrap();
        if state == "partial" || state == "failed" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    let missing: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM media_versions WHERE source_id=$1 AND status='missing'",
    )
    .bind(Uuid::parse_str(&source_id).unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(missing, 0);
    let _ = worker_stop.send(true);
    worker_handle.await.unwrap();
    pool.close().await;
}
