use std::time::{Duration, Instant};

use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;
use yunova_server::{AppState, router};

fn offline_app() -> axum::Router {
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .acquire_timeout(Duration::from_millis(100))
        .connect_lazy("postgresql://placeholder:do-not-leak@127.0.0.1:1/absent?sslmode=disable")
        .unwrap();
    router(AppState {
        pool,
        health_timeout: Duration::from_millis(100),
    })
}

async fn body(response: axum::response::Response) -> String {
    String::from_utf8(
        axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap()
}

#[tokio::test]
async fn live_succeeds_without_database_and_is_not_cacheable() {
    let response = offline_app()
        .oneshot(
            Request::builder()
                .uri("/api/v1/health/live")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert_eq!(response.headers()["content-type"], "application/json");
    let value: serde_json::Value = serde_json::from_str(&body(response).await).unwrap();
    assert_eq!(value["status"], "ok");
    assert_eq!(value["service"], "yunova-server");
}

#[tokio::test]
async fn unavailable_database_returns_503_within_budget_without_secrets() {
    let start = Instant::now();
    let response = offline_app()
        .oneshot(
            Request::builder()
                .uri("/api/v1/health/ready")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response.headers()["cache-control"], "no-store");
    let text = body(response).await;
    assert!(text.contains("not_ready"));
    assert!(!text.contains("do-not-leak"));
    assert!(!text.contains("127.0.0.1"));
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[tokio::test]
async fn unsupported_route_and_method_are_not_claimed_as_compatible() {
    for (method, path, status) in [
        ("GET", "/emby/System/Info", StatusCode::NOT_FOUND),
        (
            "POST",
            "/api/v1/health/live",
            StatusCode::METHOD_NOT_ALLOWED,
        ),
    ] {
        let response = offline_app()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), status);
    }
}

#[tokio::test]
#[ignore = "需要专用 PostgreSQL 18，设置 TEST_DATABASE_URL；CI 显式运行此项"]
async fn readiness_uses_real_postgres_18() {
    let url = std::env::var("TEST_DATABASE_URL").expect("TEST_DATABASE_URL required");
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .connect(&url)
        .await
        .unwrap();
    let version: String = sqlx::query_scalar("SHOW server_version")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(version.starts_with("18."), "需要 PostgreSQL 18");
    let app = router(AppState {
        pool: pool.clone(),
        health_timeout: Duration::from_secs(1),
    });
    let response = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/health/ready")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(body(response).await.contains("ready"));
    pool.close().await;
}
