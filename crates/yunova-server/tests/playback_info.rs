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
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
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
async fn emby_playback_info_returns_only_negotiated_known_source() {
    let pool = pool().await;
    let server = auth::server(&pool).await.unwrap();
    let uid = Uuid::new_v4();
    let did = Uuid::new_v4();
    let item = Uuid::new_v4();
    let sid = Uuid::new_v4();
    let version = Uuid::new_v4();
    sqlx::query("INSERT INTO users(id,server_id,name,password_hash,is_admin,is_hidden) VALUES($1,$2,$3,'',FALSE,FALSE)").bind(uid).bind(server.id).bind(format!("info-{uid}")).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO devices(id,server_id,device_id,client,device_name,version) VALUES($1,$2,$3,'test','test','test')").bind(did).bind(server.id).bind(format!("info-{uid}")).execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO media_items(id,server_id,title,media_type) VALUES($1,$2,'info','video')",
    )
    .bind(item)
    .bind(server.id)
    .execute(&pool)
    .await
    .unwrap();
    let root = std::env::temp_dir().join(format!("playback-info-{uid}"));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("movie.mkv"), b"container").unwrap();
    sqlx::query(
        "INSERT INTO media_sources(id,server_id,root_path,canonical_root) VALUES($1,$2,$3,$3)",
    )
    .bind(sid)
    .bind(server.id)
    .bind(root.to_string_lossy().to_string())
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO media_versions(id,item_id,source_id,relative_path,file_kind,size_bytes,mtime_ns,status,probe_status,duration_ms,video_codec,audio_codec,width,height) VALUES($1,$2,$3,'movie.mkv','video',9,0,'available','available',93000,'h264','aac',1920,1080)").bind(version).bind(item).bind(sid).execute(&pool).await.unwrap();
    let token = Uuid::new_v4().to_string();
    sqlx::query("INSERT INTO user_tokens(id,server_id,user_id,device_id,token_hash,expires_at) VALUES($1,$2,$3,$4,$5,CURRENT_TIMESTAMP+INTERVAL '1 hour')").bind(Uuid::new_v4()).bind(server.id).bind(uid).bind(did).bind(auth::token_hash(&token)).execute(&pool).await.unwrap();
    let app = router(AppState {
        pool: pool.clone(),
        health_timeout: Duration::from_millis(200),
    });
    let get_without_user = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/Items/{item}/PlaybackInfo"))
                .header("X-Emby-Token", &token)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(get_without_user.status(), StatusCode::BAD_REQUEST);
    let get_with_user = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/Items/{item}/PlaybackInfo?UserId={uid}"))
                .header("X-Emby-Token", &token)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(get_with_user.status(), StatusCode::OK);
    let get_body: Value = serde_json::from_slice(
        &axum::body::to_bytes(get_with_user.into_body(), 16 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(get_body["PlaySessionId"], Value::Null);

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/Items/{item}/PlaybackInfo"))
                .header("X-Emby-Token", &token)
                .header("Content-Type", "application/json")
                .body(Body::from(
                    serde_json::json!({"EnableDirectPlay":true,"EnableDirectStream":true})
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let value: Value = serde_json::from_slice(
        &axum::body::to_bytes(response.into_body(), 16 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(value["MediaSources"][0]["Id"], version.to_string());
    assert_eq!(value["MediaSources"][0]["RunTimeTicks"], 930000000);
    assert_eq!(value["MediaSources"][0]["SupportsDirectPlay"], true);
    assert_eq!(
        value["MediaSources"][0]["MediaStreams"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(value["PlaySessionId"], Value::Null);
    let sessions_before: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM playback_sessions WHERE server_id=$1 AND user_id=$2",
    )
    .bind(server.id)
    .bind(uid)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(sessions_before, 0);
    let no_direct = app.clone().oneshot(Request::builder().method("POST").uri(format!("/Items/{item}/PlaybackInfo")).header("X-Emby-Token",&token).header("Content-Type","application/json").body(Body::from(serde_json::json!({"EnableDirectPlay":false,"EnableDirectStream":false,"EnableTranscoding":false,"IsPlayback":true}).to_string())).unwrap()).await.unwrap();
    let no_direct_body: Value = serde_json::from_slice(
        &axum::body::to_bytes(no_direct.into_body(), 16 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(no_direct_body["ErrorCode"], "NoCompatibleStream");
    let incompatible=app.clone().oneshot(Request::builder().method("POST").uri(format!("/Items/{item}/PlaybackInfo")).header("X-Emby-Token",&token).header("Content-Type","application/json").body(Body::from(serde_json::json!({"EnableDirectPlay":false,"EnableDirectStream":false,"EnableTranscoding":false}).to_string())).unwrap()).await.unwrap();
    let value: Value = serde_json::from_slice(
        &axum::body::to_bytes(incompatible.into_body(), 16 * 1024)
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(value["ErrorCode"], "NoCompatibleStream");
    std::fs::remove_dir_all(root).unwrap();
    pool.close().await;
}
