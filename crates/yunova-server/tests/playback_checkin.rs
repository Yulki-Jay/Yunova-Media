use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use serde_json::Value;
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::time::Duration;
use tower::ServiceExt;
use uuid::Uuid;
use yunova_server::{AppState, auth, db, router};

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

async fn call(
    app: &axum::Router,
    method: &str,
    uri: &str,
    token: &str,
    body: Option<Value>,
) -> axum::response::Response {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header("X-Emby-Token", token);
    if body.is_some() {
        request = request.header("Content-Type", "application/json");
    }
    app.clone()
        .oneshot(
            request
                .body(body.map_or_else(Body::empty, |value| Body::from(value.to_string())))
                .unwrap(),
        )
        .await
        .unwrap()
}

#[tokio::test]
#[ignore = "需要专用 PostgreSQL 18，设置 TEST_DATABASE_URL"]
async fn emby_playback_checkins_share_opaque_session_mapping_and_playstate() {
    let pool = pool().await;
    let server = auth::server(&pool).await.unwrap();
    let user = Uuid::new_v4();
    let device = Uuid::new_v4();
    let source = Uuid::new_v4();
    let item = Uuid::new_v4();
    let version = Uuid::new_v4();
    sqlx::query("INSERT INTO users(id,server_id,name,password_hash,is_admin,is_hidden) VALUES($1,$2,$3,'',FALSE,FALSE)")
        .bind(user).bind(server.id).bind(format!("checkin-{user}"))
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO devices(id,server_id,device_id,client,device_name,version) VALUES($1,$2,$3,'test','test','test')")
        .bind(device).bind(server.id).bind(format!("checkin-{user}"))
        .execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO media_items(id,server_id,title,media_type) VALUES($1,$2,'checkin','video')",
    )
    .bind(item)
    .bind(server.id)
    .execute(&pool)
    .await
    .unwrap();
    let root = std::env::temp_dir().join(format!("playback-checkin-{user}"));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("movie.mp4"), b"media-data").unwrap();
    sqlx::query(
        "INSERT INTO media_sources(id,server_id,root_path,canonical_root) VALUES($1,$2,$3,$3)",
    )
    .bind(source)
    .bind(server.id)
    .bind(root.to_string_lossy().to_string())
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO media_versions(id,item_id,source_id,relative_path,file_kind,size_bytes,mtime_ns,status,probe_status,duration_ms,video_codec,audio_codec) VALUES($1,$2,$3,'movie.mp4','video',10,0,'available','available',10000,'h264','aac')")
        .bind(version).bind(item).bind(source).execute(&pool).await.unwrap();
    let token = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO user_tokens(id,server_id,user_id,device_id,token_hash,expires_at) VALUES($1,$2,$3,$4,$5,CURRENT_TIMESTAMP+INTERVAL '1 hour')")
        .bind(Uuid::new_v4()).bind(server.id).bind(user).bind(device).bind(auth::token_hash(&token))
        .execute(&pool).await.unwrap();
    let app = router(AppState {
        pool: pool.clone(),
        health_timeout: Duration::from_millis(200),
    });

    let info = call(
        &app,
        "POST",
        &format!("/Items/{item}/PlaybackInfo"),
        &token,
        Some(serde_json::json!({
            "EnableDirectPlay":true,"EnableDirectStream":true,"IsPlayback":true
        })),
    )
    .await;
    assert_eq!(info.status(), StatusCode::OK);
    let info: Value = serde_json::from_slice(
        &axum::body::to_bytes(info.into_body(), 16 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    let play_session_id = info["PlaySessionId"].as_str().unwrap();
    assert_ne!(play_session_id, "");
    let internal_id: Uuid = sqlx::query_scalar("SELECT session_id FROM playback_session_aliases WHERE server_id=$1 AND user_id=$2 AND device_id=$3 AND play_session_id=$4")
        .bind(server.id).bind(user).bind(device).bind(play_session_id).fetch_one(&pool).await.unwrap();
    assert_ne!(internal_id.to_string(), play_session_id);

    let started = call(
        &app,
        "POST",
        "/Sessions/Playing",
        &token,
        Some(serde_json::json!({
            "SessionId":"emby-session-is-not-a-yunova-uuid","PlaySessionId":play_session_id,
            "ItemId":item,"MediaSourceId":version,"PositionTicks":0,"RunTimeTicks":100_000_000
        })),
    )
    .await;
    assert_eq!(started.status(), StatusCode::NO_CONTENT);
    sqlx::query("INSERT INTO playback_stream_grants(id,session_id,server_id,user_id,device_id,version_id,token_hash,expires_at) VALUES($1,$2,$3,$4,$5,$6,$7,CURRENT_TIMESTAMP+INTERVAL '1 hour')")
        .bind(Uuid::new_v4()).bind(internal_id).bind(server.id).bind(user).bind(device).bind(version).bind(auth::token_hash("checkin-grant"))
        .execute(&pool).await.unwrap();
    let second_user = Uuid::new_v4();
    let second_device = Uuid::new_v4();
    sqlx::query("INSERT INTO users(id,server_id,name,password_hash,is_admin,is_hidden) VALUES($1,$2,$3,'',FALSE,FALSE)")
        .bind(second_user).bind(server.id).bind(format!("other-checkin-{user}"))
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO devices(id,server_id,device_id,client,device_name,version) VALUES($1,$2,$3,'test','other','test')")
        .bind(second_device).bind(server.id).bind(format!("other-device-{user}"))
        .execute(&pool).await.unwrap();
    let second_user_token = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO user_tokens(id,server_id,user_id,device_id,token_hash,expires_at) VALUES($1,$2,$3,$4,$5,CURRENT_TIMESTAMP+INTERVAL '1 hour')")
        .bind(Uuid::new_v4()).bind(server.id).bind(second_user).bind(second_device).bind(auth::token_hash(&second_user_token))
        .execute(&pool).await.unwrap();
    let other_user_attempt = call(&app, "POST", "/Sessions/Playing/Progress", &second_user_token, Some(serde_json::json!({
        "SessionId":"emby-session-is-not-a-yunova-uuid","PlaySessionId":play_session_id,"ItemId":item,"MediaSourceId":version,"PositionTicks":96_000_000
    }))).await;
    assert_eq!(other_user_attempt.status(), StatusCode::FORBIDDEN);
    let same_user_other_device_token = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO user_tokens(id,server_id,user_id,device_id,token_hash,expires_at) VALUES($1,$2,$3,$4,$5,CURRENT_TIMESTAMP+INTERVAL '1 hour')")
        .bind(Uuid::new_v4()).bind(server.id).bind(user).bind(second_device).bind(auth::token_hash(&same_user_other_device_token))
        .execute(&pool).await.unwrap();
    let other_device_attempt = call(&app, "POST", "/Sessions/Playing/Progress", &same_user_other_device_token, Some(serde_json::json!({
        "SessionId":"emby-session-is-not-a-yunova-uuid","PlaySessionId":play_session_id,"ItemId":item,"MediaSourceId":version,"PositionTicks":96_000_000
    }))).await;
    assert_eq!(other_device_attempt.status(), StatusCode::FORBIDDEN);
    let progress = call(&app, "POST", "/Sessions/Playing/Progress", &token, Some(serde_json::json!({
        "PlaySessionId":play_session_id,
        "ItemId":item,"MediaSourceId":version,"PositionTicks":95_000_000,"RunTimeTicks":100_000_000
    }))).await;
    assert_eq!(progress.status(), StatusCode::NO_CONTENT);
    let summary = call(
        &app,
        "GET",
        &format!("/api/v1/playback/progress/{item}"),
        &token,
        None,
    )
    .await;
    assert_eq!(summary.status(), StatusCode::OK);
    let summary: Value = serde_json::from_slice(
        &axum::body::to_bytes(summary.into_body(), 4096)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(summary["positionMs"], 9500);
    assert_eq!(summary["completed"], false);

    let unknown = call(
        &app,
        "POST",
        "/Sessions/Playing/Progress",
        &token,
        Some(serde_json::json!({
            "SessionId":"emby-session-is-not-a-yunova-uuid","PlaySessionId":"opaque-but-unmapped","ItemId":item,"PositionTicks":100
        })),
    )
    .await;
    assert_eq!(unknown.status(), StatusCode::FORBIDDEN);
    let wrong_source = call(&app, "POST", "/Sessions/Playing/Progress", &token, Some(serde_json::json!({
        "SessionId":"emby-session-is-not-a-yunova-uuid","PlaySessionId":play_session_id,"ItemId":item,"MediaSourceId":Uuid::new_v4(),"PositionTicks":100
    }))).await;
    assert_eq!(wrong_source.status(), StatusCode::FORBIDDEN);

    let ping = call(
        &app,
        "POST",
        &format!("/Sessions/Playing/Ping?PlaySessionId={play_session_id}"),
        &token,
        None,
    )
    .await;
    assert_eq!(ping.status(), StatusCode::OK);
    let ping_without_id = call(&app, "POST", "/Sessions/Playing/Ping", &token, None).await;
    assert_eq!(ping_without_id.status(), StatusCode::OK);
    let bad_ping = call(
        &app,
        "POST",
        "/Sessions/Playing/Ping?PlaySessionId=opaque-but-unmapped",
        &token,
        None,
    )
    .await;
    assert_eq!(bad_ping.status(), StatusCode::FORBIDDEN);
    let manual = call(
        &app,
        "POST",
        &format!("/Users/{user}/PlayedItems/{item}?DatePlayed=20261220131415"),
        &token,
        None,
    )
    .await;
    assert_eq!(manual.status(), StatusCode::OK);
    let value: Value = serde_json::from_slice(
        &axum::body::to_bytes(manual.into_body(), 4096)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(value["Played"], true);
    let date = value["LastPlayedDate"].as_str().unwrap();
    assert!(date.starts_with("2026-12-20T13:14:15"));
    let unplayed = call(
        &app,
        "DELETE",
        &format!("/Users/{user}/PlayedItems/{item}"),
        &token,
        None,
    )
    .await;
    assert_eq!(unplayed.status(), StatusCode::OK);
    let value: Value = serde_json::from_slice(
        &axum::body::to_bytes(unplayed.into_body(), 4096)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(value["Played"], false);
    assert_eq!(value["PlayCount"], 0);

    let stopped = call(
        &app,
        "POST",
        "/Sessions/Playing/Stopped",
        &token,
        Some(serde_json::json!({
            "SessionId":"emby-session-is-not-a-yunova-uuid","PlaySessionId":play_session_id,
            "ItemId":item,"PositionTicks":95_000_000
        })),
    )
    .await;
    assert_eq!(stopped.status(), StatusCode::NO_CONTENT);
    let completed: bool = sqlx::query_scalar(
        "SELECT completed FROM playback_progress WHERE server_id=$1 AND user_id=$2 AND item_id=$3",
    )
    .bind(server.id)
    .bind(user)
    .bind(item)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(completed);
    let played: (bool, i32) = sqlx::query_as("SELECT played,play_count FROM user_item_data WHERE server_id=$1 AND user_id=$2 AND item_id=$3")
        .bind(server.id).bind(user).bind(item).fetch_one(&pool).await.unwrap();
    assert_eq!(played, (true, 1));
    let state: String = sqlx::query_scalar("SELECT state FROM playback_sessions WHERE id=$1")
        .bind(internal_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(state, "ended");
    let ended_ping = call(
        &app,
        "POST",
        &format!("/Sessions/Playing/Ping?PlaySessionId={play_session_id}"),
        &token,
        None,
    )
    .await;
    assert_eq!(ended_ping.status(), StatusCode::FORBIDDEN);
    let revoked: Option<time::OffsetDateTime> =
        sqlx::query_scalar("SELECT revoked_at FROM playback_stream_grants WHERE session_id=$1")
            .bind(internal_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(revoked.is_some());

    std::fs::remove_dir_all(root).unwrap();
    pool.close().await;
}
