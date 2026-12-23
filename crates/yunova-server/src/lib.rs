pub mod auth;
pub mod cloud;
pub mod config;
pub mod db;
pub mod emby;
pub mod emby_ws;
pub mod media;
pub mod metadata;
pub mod playback;
pub mod probe_media;
pub mod tasks;
pub mod worker;

use std::sync::atomic::{AtomicU64, Ordering};
use std::{sync::Arc, time::Duration};

use axum::{
    Json, Router,
    extract::State,
    http::{StatusCode, header},
    routing::get,
};
use serde::Serialize;
use sqlx::PgPool;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub health_timeout: Duration,
    pub metrics: Arc<Metrics>,
}

#[derive(Default)]
pub struct Metrics {
    pub requests_total: AtomicU64,
    pub requests_failed: AtomicU64,
    pub bytes_streamed: AtomicU64,
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
    service: &'static str,
    version: &'static str,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .merge(emby::routes())
        .merge(emby_ws::routes())
        .merge(cloud::routes())
        .merge(media::routes())
        .merge(playback::routes())
        .route("/api/v1/health/live", get(live))
        .route("/api/v1/health/ready", get(ready))
        .route("/api/v1/metrics", get(metrics_endpoint))
        .with_state(state.clone())
        .layer(tower_http::trace::TraceLayer::new_for_http().make_span_with(|request: &axum::http::Request<_>| {
            tracing::info_span!("http_request", method = %request.method(), path = %request.uri().path())
        }).on_request(|_request: &axum::http::Request<_>, _span: &tracing::Span| {}))
}

fn response(status: &'static str, code: StatusCode) -> impl axum::response::IntoResponse {
    (
        code,
        [(header::CACHE_CONTROL, "no-store")],
        Json(Health {
            status,
            service: "yunova-server",
            version: env!("CARGO_PKG_VERSION"),
        }),
    )
}

async fn live() -> impl axum::response::IntoResponse {
    response("ok", StatusCode::OK)
}

async fn ready(State(state): State<AppState>) -> impl axum::response::IntoResponse {
    let check = sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(&state.pool);
    if matches!(
        tokio::time::timeout(state.health_timeout, check).await,
        Ok(Ok(1))
    ) {
        response("ready", StatusCode::OK)
    } else {
        // 不输出数据库错误、地址或凭据；健康探针是公开接口。
        response("not_ready", StatusCode::SERVICE_UNAVAILABLE)
    }
}

async fn metrics_endpoint(State(state): State<AppState>) -> impl axum::response::IntoResponse {
    let body = format!(
        "# TYPE yunova_requests_total counter\nyunova_requests_total {}\n# TYPE yunova_requests_failed counter\nyunova_requests_failed {}\n# TYPE yunova_stream_bytes_total counter\nyunova_stream_bytes_total {}\n",
        state.metrics.requests_total.load(Ordering::Relaxed),
        state.metrics.requests_failed.load(Ordering::Relaxed),
        state.metrics.bytes_streamed.load(Ordering::Relaxed)
    );
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/plain; version=0.0.4")],
        body,
    )
}
