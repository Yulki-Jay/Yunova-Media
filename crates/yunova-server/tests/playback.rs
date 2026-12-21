use std::{fs, time::Duration};

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use sqlx::{PgPool, postgres::PgPoolOptions};
use tower::ServiceExt;
use uuid::Uuid;
use yunova_server::{AppState, auth, db, playback, router};

async fn pool() -> PgPool {
    let url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL required");
    let pool = PgPoolOptions::new()
        .max_connections(8)
        .connect(&url)
        .await
        .unwrap();
    db::migrate(&pool).await.unwrap();
    pool
}

#[tokio::test]
#[ignore = "需要专用 PostgreSQL 18，设置 TEST_DATABASE_URL"]
async fn idle_sessions_are_stopped_and_stream_grants_revoked() {
    let pool = pool().await;
    let server = auth::server(&pool).await.unwrap();
    let uid = Uuid::new_v4();
    let did = Uuid::new_v4();
    let item = Uuid::new_v4();
    let source = Uuid::new_v4();
    let version = Uuid::new_v4();
    sqlx::query("INSERT INTO users(id,server_id,name,password_hash,is_admin,is_hidden) VALUES($1,$2,$3,'',FALSE,FALSE)").bind(uid).bind(server.id).bind(format!("cleanup-{uid}")).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO devices(id,server_id,device_id,client,device_name,version) VALUES($1,$2,$3,'test','test','test')").bind(did).bind(server.id).bind(format!("cleanup-{uid}")).execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO media_items(id,server_id,title,media_type) VALUES($1,$2,'idle','video')",
    )
    .bind(item)
    .bind(server.id)
    .execute(&pool)
    .await
    .unwrap();
    let root = std::env::temp_dir().join(format!("cleanup-{uid}"));
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("x.mp4"), b"123").unwrap();
    sqlx::query(
        "INSERT INTO media_sources(id,server_id,root_path,canonical_root) VALUES($1,$2,$3,$3)",
    )
    .bind(source)
    .bind(server.id)
    .bind(root.to_string_lossy().to_string())
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO media_versions(id,item_id,source_id,relative_path,file_kind,size_bytes,mtime_ns,status,probe_status) VALUES($1,$2,$3,'x.mp4','video',3,0,'available','unavailable')").bind(version).bind(item).bind(source).execute(&pool).await.unwrap();
    let session = Uuid::new_v4();
    sqlx::query("INSERT INTO playback_sessions(id,server_id,user_id,device_id,item_id,version_id,last_reported_at) VALUES($1,$2,$3,$4,$5,$6,clock_timestamp()-INTERVAL '1 hour')").bind(session).bind(server.id).bind(uid).bind(did).bind(item).bind(version).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO playback_stream_grants(id,session_id,server_id,user_id,device_id,version_id,token_hash,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7,clock_timestamp()+INTERVAL '1 hour')").bind(Uuid::new_v4()).bind(session).bind(server.id).bind(uid).bind(did).bind(version).bind(auth::token_hash("probe-token")).execute(&pool).await.unwrap();
    assert_eq!(
        playback::worker::expire_idle_sessions(&pool, Duration::from_secs(30 * 60))
            .await
            .unwrap(),
        1
    );
    let state: String = sqlx::query_scalar("SELECT state FROM playback_sessions WHERE id=$1")
        .bind(session)
        .fetch_one(&pool)
        .await
        .unwrap();
    let revoked: Option<time::OffsetDateTime> =
        sqlx::query_scalar("SELECT revoked_at FROM playback_stream_grants WHERE session_id=$1")
            .bind(session)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(state, "stopped");
    assert!(revoked.is_some());
    fs::remove_dir_all(root).unwrap();
    pool.close().await;
}

#[tokio::test]
#[ignore = "需要专用 PostgreSQL 18，设置 TEST_DATABASE_URL"]
async fn playback_progress_rejects_stale_sequence() {
    let pool = pool().await;
    let server = auth::server(&pool).await.unwrap();
    let uid = Uuid::new_v4();
    let did = Uuid::new_v4();
    let sid = Uuid::new_v4();
    let item = Uuid::new_v4();
    let version = Uuid::new_v4();
    sqlx::query("INSERT INTO users(id,server_id,name,password_hash,is_admin,is_hidden) VALUES($1,$2,$3,'',FALSE,FALSE)").bind(uid).bind(server.id).bind(format!("play-{uid}")).execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO devices(id,server_id,device_id,client,device_name,version) VALUES($1,$2,$3,'test','test','test')",
    )
    .bind(did)
    .bind(server.id)
    .bind(format!("device-{uid}"))
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO media_items(id,server_id,title,media_type) VALUES($1,$2,'Movie','video')",
    )
    .bind(item)
    .bind(server.id)
    .execute(&pool)
    .await
    .unwrap();
    let root = std::env::temp_dir().join(format!("playback-{sid}"));
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("Movie.mp4"), b"0123456789").unwrap();
    sqlx::query(
        "INSERT INTO media_sources(id,server_id,root_path,canonical_root) VALUES($1,$2,$3,$3)",
    )
    .bind(sid)
    .bind(server.id)
    .bind(root.to_string_lossy().to_string())
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO media_versions(id,item_id,source_id,relative_path,file_kind,size_bytes,mtime_ns,status,probe_status) VALUES($1,$2,$3,'Movie.mp4','video',10,0,'available','unavailable')").bind(version).bind(item).bind(sid).execute(&pool).await.unwrap();
    let token = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO user_tokens(id,server_id,user_id,device_id,token_hash,expires_at) VALUES($1,$2,$3,$4,$5,CURRENT_TIMESTAMP+INTERVAL '1 hour')").bind(Uuid::new_v4()).bind(server.id).bind(uid).bind(did).bind(auth::token_hash(&token)).execute(&pool).await.unwrap();
    let app = router(AppState {
        pool: pool.clone(),
        health_timeout: Duration::from_millis(200),
    });
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v1/playback/stream/{version}"))
                .header("X-Emby-Token", &token)
                .header("Range", "bytes=2-5")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(
        axum::body::to_bytes(response.into_body(), 100)
            .await
            .unwrap()
            .as_ref(),
        b"2345"
    );
    let head = app
        .clone()
        .oneshot(
            Request::builder()
                .method("HEAD")
                .uri(format!("/api/v1/playback/stream/{version}"))
                .header("X-Emby-Token", &token)
                .header("Range", "bytes=2-5")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(head.status(), StatusCode::PARTIAL_CONTENT);
    assert!(
        axum::body::to_bytes(head.into_body(), 100)
            .await
            .unwrap()
            .is_empty()
    );
    let invalid = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v1/playback/stream/{version}"))
                .header("X-Emby-Token", &token)
                .header("Range", "bytes=99-")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(invalid.status(), StatusCode::RANGE_NOT_SATISFIABLE);
    assert_eq!(
        invalid.headers().get("content-range").unwrap(),
        "bytes */10"
    );
    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/playback/sessions")
                .header("X-Emby-Token", &token)
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::json!({"itemId":item,"versionId":version,"durationMs":10000})
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(created.status(), StatusCode::CREATED);
    let created: serde_json::Value = serde_json::from_slice(
        &axum::body::to_bytes(created.into_body(), 4096)
            .await
            .unwrap(),
    )
    .unwrap();
    let stream_token = created["streamToken"].as_str().unwrap();
    let granted = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!(
                    "/api/v1/playback/stream/{version}?streamToken={stream_token}"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(granted.status(), StatusCode::OK);
    let session_id = created["id"].as_str().unwrap();
    let fresh_session = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/playback/sessions")
                .header("X-Emby-Token", &token)
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::json!({"itemId":item,"versionId":version,"durationMs":10000})
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fresh_session.status(), StatusCode::CREATED);
    let fresh_session: serde_json::Value = serde_json::from_slice(
        &axum::body::to_bytes(fresh_session.into_body(), 4096)
            .await
            .unwrap(),
    )
    .unwrap();
    let fresh_session_id = fresh_session["id"].as_str().unwrap();
    let stale_old = app.clone().oneshot(Request::builder().method("POST").uri(format!("/api/v1/playback/sessions/{session_id}/progress"))
        .header("X-Emby-Token", &token).header("Content-Type", "application/json")
        .body(Body::from(serde_json::json!({"sessionId":session_id,"positionMs":10,"durationMs":10000,"sequence":10,"state":"playing"}).to_string())).unwrap()).await.unwrap();
    assert_eq!(stale_old.status(), StatusCode::OK);
    let fresh_progress = app.clone().oneshot(Request::builder().method("POST").uri(format!("/api/v1/playback/sessions/{fresh_session_id}/progress"))
        .header("X-Emby-Token", &token).header("Content-Type", "application/json")
        .body(Body::from(serde_json::json!({"sessionId":fresh_session_id,"positionMs":2000,"durationMs":10000,"sequence":1,"state":"playing"}).to_string())).unwrap()).await.unwrap();
    assert_eq!(fresh_progress.status(), StatusCode::OK);
    let latest_position: i64 = sqlx::query_scalar("SELECT position_ms FROM playback_progress WHERE server_id=$1 AND user_id=$2 AND item_id=$3")
        .bind(server.id).bind(uid).bind(item).fetch_one(&pool).await.unwrap();
    assert_eq!(
        latest_position, 2000,
        "a late high-sequence old session must not override the newer session order"
    );
    let other_version = Uuid::new_v4();
    fs::write(root.join("Other.mp4"), b"other movie").unwrap();
    sqlx::query("INSERT INTO media_versions(id,item_id,source_id,relative_path,file_kind,size_bytes,mtime_ns,status,probe_status) VALUES($1,$2,$3,'Other.mp4','video',11,0,'available','unavailable')")
        .bind(other_version).bind(item).bind(sid).execute(&pool).await.unwrap();
    let other_device = Uuid::new_v4();
    sqlx::query("INSERT INTO devices(id,server_id,device_id,client,device_name,version) VALUES($1,$2,$3,'test','test','test')")
        .bind(other_device).bind(server.id).bind(format!("other-{uid}")).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO playback_sessions(id,server_id,user_id,device_id,item_id,version_id,duration_ms) VALUES($1,$2,$3,$4,$5,$6,10000)")
        .bind(Uuid::new_v4()).bind(server.id).bind(uid).bind(other_device).bind(item).bind(other_version).execute(&pool).await.unwrap();
    let denied_renewal = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!(
                    "/api/v1/playback/items/{other_version}/stream-token"
                ))
                .header("X-Emby-Token", &token)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(denied_renewal.status(), StatusCode::FORBIDDEN);
    for (sequence, position, expected) in [
        (2_i64, 3200_i64, StatusCode::OK),
        (1_i64, 100_i64, StatusCode::TOO_MANY_REQUESTS),
    ] {
        let response = app.clone().oneshot(Request::builder().method("POST").uri(format!("/api/v1/playback/sessions/{fresh_session_id}/progress"))
            .header("X-Emby-Token", &token).header("Content-Type", "application/json")
            .body(Body::from(serde_json::json!({"sessionId":fresh_session_id,"positionMs":position,"durationMs":10000,"sequence":sequence,"state":"playing"}).to_string())).unwrap()).await.unwrap();
        assert_eq!(response.status(), expected);
    }
    let persisted: i64 = sqlx::query_scalar("SELECT position_ms FROM playback_progress WHERE server_id=$1 AND user_id=$2 AND item_id=$3")
        .bind(server.id).bind(uid).bind(item).fetch_one(&pool).await.unwrap();
    assert_eq!(persisted, 3200);
    let stopped = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/playback/sessions/{session_id}"))
                .header("X-Emby-Token", &token)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(stopped.status(), StatusCode::NO_CONTENT);
    let revoked = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!(
                    "/api/v1/playback/stream/{version}?streamToken={stream_token}"
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(revoked.status(), StatusCode::UNAUTHORIZED);
    fs::remove_dir_all(root).unwrap();
    pool.close().await;
}
