use axum::http::HeaderMap;
use sqlx::{PgPool, postgres::PgPoolOptions};
use yunova_server::{
    auth::{self, AuthMetadata, LoginRequest},
    db,
};

async fn pool() -> PgPool {
    let url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL required");
    let pool = PgPoolOptions::new()
        .max_connections(4)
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
    db::migrate(&pool).await.expect("apply migrations");
    sqlx::query("TRUNCATE servers CASCADE")
        .execute(&pool)
        .await
        .expect("clear identity test data");
    pool
}

#[tokio::test]
#[ignore = "需要专用 PostgreSQL 18，设置 TEST_DATABASE_URL"]
async fn migration_bootstrap_login_authenticate_and_logout_are_persistent() {
    let pool = pool().await;
    let user_id = auth::create_local_user(
        &pool,
        "integration-admin".into(),
        "a-long-integration-password".into(),
        true,
    )
    .await
    .unwrap();
    let server = auth::server(&pool).await.unwrap();
    let result = auth::login(
        &pool,
        server.id,
        AuthMetadata {
            client: Some("integration".into()),
            device: Some("test device".into()),
            device_id: Some("integration-device".into()),
            version: Some("1".into()),
            ..Default::default()
        },
        LoginRequest {
            username: "integration-admin".into(),
            password: "a-long-integration-password".into(),
        },
    )
    .await
    .unwrap();
    assert_eq!(result.user.id, user_id);
    assert!(!result.access_token.is_empty());
    let stored: String = sqlx::query_scalar("SELECT token_hash FROM user_tokens WHERE user_id=$1")
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, auth::token_hash(&result.access_token));
    assert!(!stored.contains(&result.access_token));
    let mut headers = HeaderMap::new();
    headers.insert("X-Emby-Token", result.access_token.parse().unwrap());
    let parsed = auth::parse_credentials(&headers, None).unwrap();
    let context = auth::authenticate(&pool, server.id, &parsed).await.unwrap();
    assert_eq!(context.user_id, user_id);
    auth::logout(&pool, &context).await.unwrap();
    assert!(matches!(
        auth::authenticate(&pool, server.id, &parsed).await,
        Err(auth::AuthError::Unauthorized)
    ));
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM sessions WHERE ended_at IS NOT NULL AND user_id=$1"
        )
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .unwrap(),
        1
    );
    pool.close().await;
}

#[tokio::test]
#[ignore = "需要专用 PostgreSQL 18，设置 TEST_DATABASE_URL"]
async fn wrong_password_is_limited_and_disabled_users_cannot_login() {
    let pool = pool().await;
    let user_id = auth::create_local_user(
        &pool,
        "integration-user".into(),
        "a-long-integration-password".into(),
        true,
    )
    .await
    .unwrap();
    let server = auth::server(&pool).await.unwrap();
    let metadata = AuthMetadata {
        device_id: Some("integration-device".into()),
        ..Default::default()
    };
    for _ in 0..5 {
        let error = auth::login(
            &pool,
            server.id,
            metadata.clone(),
            LoginRequest {
                username: "integration-user".into(),
                password: "not-the-password".into(),
            },
        )
        .await
        .err()
        .expect("login should be denied");
        assert!(matches!(error, auth::AuthError::Unauthorized));
    }
    let error = auth::login(
        &pool,
        server.id,
        metadata.clone(),
        LoginRequest {
            username: "integration-user".into(),
            password: "a-long-integration-password".into(),
        },
    )
    .await
    .err()
    .expect("login should be denied");
    assert!(matches!(error, auth::AuthError::Unauthorized));
    sqlx::query("UPDATE users SET locked_until=NULL, is_disabled=TRUE WHERE id=$1")
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    let error = auth::login(
        &pool,
        server.id,
        metadata,
        LoginRequest {
            username: "integration-user".into(),
            password: "a-long-integration-password".into(),
        },
    )
    .await
    .err()
    .expect("login should be denied");
    assert!(matches!(error, auth::AuthError::Unauthorized));
    pool.close().await;
}
