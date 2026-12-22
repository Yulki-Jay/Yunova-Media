pub mod auth;
pub mod cloud;
pub mod config;
pub mod db;
pub mod emby;
pub mod media;
pub mod metadata;
pub mod playback;
pub mod probe_media;
pub mod tasks;
pub mod worker;

use std::time::Duration;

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
        .merge(cloud::routes())
        .merge(media::routes())
        .merge(playback::routes())
        .route("/api/v1/health/live", get(live))
        .route("/api/v1/health/ready", get(ready))
        .with_state(state)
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
