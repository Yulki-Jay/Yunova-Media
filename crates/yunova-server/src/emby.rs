//! 静态 Emby 4.1.1.0 规格的最小候选路由；尚未对 4.10.3.0 实例验收。
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::json;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{self, AuthContext, AuthError, LoginRequest},
};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/System/Info/Public", get(public_info))
        .route("/Users/Public", get(public_users))
        .route("/Users/AuthenticateByName", post(login))
        .route("/Sessions/Logout", post(logout))
        .route("/System/Info", get(system_info))
        .route("/Users", get(users))
        .route("/Users/{id}", get(user))
        .route("/Sessions", get(sessions))
        .route("/Devices", get(devices))
        .layer(DefaultBodyLimit::max(8192))
}

fn json_response(value: impl serde::Serialize) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Json(value)).into_response()
}

async fn public_info(State(state): State<AppState>) -> Result<Response, AuthError> {
    let server = auth::server(&state.pool).await?;
    let complete: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE server_id=$1 AND is_admin)")
            .bind(server.id)
            .fetch_one(&state.pool)
            .await
            .map_err(|_| AuthError::Unavailable)?;
    // 不伪装成 Emby 版本；地址由实际连接方确定，避免信任任意 Host。
    Ok(json_response(json!({
        "Id": server.id, "ServerName": server.name,
        "Version": env!("CARGO_PKG_VERSION"), "ProductName": "Yunova Media",
        "StartupWizardCompleted": complete
    })))
}

async fn public_users(State(state): State<AppState>) -> Result<Response, AuthError> {
    let server = auth::server(&state.pool).await?;
    Ok(json_response(
        auth::public_users(&state.pool, server.id).await?,
    ))
}

async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    request: Result<Json<LoginRequest>, JsonRejection>,
) -> Result<Response, AuthError> {
    let Json(request) = request.map_err(|_| AuthError::BadRequest)?;
    let metadata = auth::parse_credentials(&headers, None)?;
    let server = auth::server(&state.pool).await?;
    Ok(json_response(
        auth::login(&state.pool, server.id, metadata, request).await?,
    ))
}

async fn logout(
    State(state): State<AppState>,
    context: AuthContext,
) -> Result<Response, AuthError> {
    auth::logout(&state.pool, &context).await?;
    Ok((
        StatusCode::NO_CONTENT,
        [(header::CACHE_CONTROL, "no-store")],
    )
        .into_response())
}

async fn system_info(
    State(state): State<AppState>,
    context: AuthContext,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    public_info(State(state)).await
}

#[derive(sqlx::FromRow)]
struct UserRow {
    id: Uuid,
    name: String,
    server_id: Uuid,
    is_admin: bool,
    is_disabled: bool,
}

impl From<UserRow> for auth::UserSummary {
    fn from(row: UserRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            server_id: row.server_id,
            policy: auth::UserPolicy {
                is_administrator: row.is_admin,
                is_disabled: row.is_disabled,
            },
        }
    }
}

async fn users(State(state): State<AppState>, context: AuthContext) -> Result<Response, AuthError> {
    context.require_admin()?;
    let rows: Vec<UserRow> = sqlx::query_as("SELECT id,name,server_id,is_admin,is_disabled FROM users WHERE server_id=$1 ORDER BY name,id LIMIT 100")
        .bind(context.server_id).fetch_all(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    Ok(json_response(
        rows.into_iter()
            .map(auth::UserSummary::from)
            .collect::<Vec<_>>(),
    ))
}

async fn user(
    State(state): State<AppState>,
    context: AuthContext,
    Path(id): Path<String>,
) -> Result<Response, AuthError> {
    let id = Uuid::parse_str(&id).map_err(|_| AuthError::BadRequest)?;
    context.require_user(id)?;
    let row: UserRow = sqlx::query_as(
        "SELECT id,name,server_id,is_admin,is_disabled FROM users WHERE server_id=$1 AND id=$2",
    )
    .bind(context.server_id)
    .bind(id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?
    .ok_or(AuthError::Forbidden)?;
    Ok(json_response(auth::UserSummary::from(row)))
}

#[derive(sqlx::FromRow)]
struct DeviceRow {
    id: String,
    client: String,
    device_name: String,
    version: String,
    last_activity: time::OffsetDateTime,
    user_id: Option<Uuid>,
}

async fn devices(
    State(state): State<AppState>,
    context: AuthContext,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let rows:Vec<DeviceRow>=sqlx::query_as("SELECT d.device_id AS id,d.client,d.device_name,d.version,COALESCE(max(s.started_at),CURRENT_TIMESTAMP) AS last_activity,(SELECT s.user_id FROM sessions s WHERE s.device_id=d.id AND s.server_id=d.server_id ORDER BY s.started_at DESC LIMIT 1) AS user_id FROM devices d LEFT JOIN sessions s ON s.device_id=d.id AND s.server_id=d.server_id WHERE d.server_id=$1 GROUP BY d.id ORDER BY last_activity DESC,d.device_id LIMIT 500")
        .bind(context.server_id).fetch_all(&state.pool).await.map_err(|_|AuthError::Unavailable)?;
    let items:Vec<serde_json::Value>=rows.into_iter().map(|row|serde_json::json!({"Id":row.id,"DeviceName":row.device_name,"AppName":row.client,"AppVersion":row.version,"LastActivityDate":row.last_activity,"UserId":row.user_id})).collect();
    Ok(json_response(
        serde_json::json!({"Items":items,"TotalRecordCount":items.len()}),
    ))
}

async fn sessions(
    State(state): State<AppState>,
    context: AuthContext,
) -> Result<Response, AuthError> {
    // 普通用户仅可读取自己的会话；管理员可读取本服务器内会话。
    let rows: Vec<SessionRow> = sqlx::query_as(
        r#"SELECT s.id,s.user_id,d.device_id,d.client,d.device_name,d.version
           FROM sessions s JOIN devices d ON d.id=s.device_id AND d.server_id=s.server_id
           WHERE s.server_id=$1 AND ($2 OR s.user_id=$3) AND s.ended_at IS NULL
           ORDER BY s.started_at,s.id LIMIT 100"#,
    )
    .bind(context.server_id)
    .bind(context.is_admin)
    .bind(context.user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    Ok(json_response(
        rows.into_iter()
            .map(|row| auth::SessionInfo {
                id: row.id,
                user_id: row.user_id,
                device_id: row.device_id,
                client: row.client,
                device_name: row.device_name,
                application_version: row.version,
            })
            .collect::<Vec<_>>(),
    ))
}

#[derive(sqlx::FromRow)]
struct SessionRow {
    id: Uuid,
    user_id: Uuid,
    device_id: String,
    client: String,
    device_name: String,
    version: String,
}
