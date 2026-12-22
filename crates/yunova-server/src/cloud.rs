//! M3 remote-source adapters. Credentials are never returned to clients.
use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use std::time::Duration;
use uuid::Uuid;

use crate::{
    AppState,
    auth::{AuthContext, AuthError},
};

const MAX_BODY: usize = 1024 * 1024;
const MAX_ENTRIES: usize = 1000;

#[derive(Debug, FromRow)]
struct Connection {
    kind: String,
    endpoint: Option<String>,
    _config: serde_json::Value,
}

#[derive(Debug, Deserialize)]
struct EntryQuery {
    path: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RemoteEntry {
    href: String,
    name: String,
    collection: bool,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/media/connections/{id}/probe",
            get(probe_connection),
        )
        .route("/api/v1/media/connections/{id}/entries", get(list_entries))
        .route(
            "/api/v1/media/connections/{id}/media/{*tail}",
            get(proxy_media),
        )
}

async fn connection(
    pool: &sqlx::PgPool,
    context: &AuthContext,
    id: Uuid,
) -> Result<Connection, AuthError> {
    sqlx::query_as(
        "SELECT kind,endpoint,config FROM media_source_connections WHERE id=$1 AND server_id=$2",
    )
    .bind(id)
    .bind(context.server_id)
    .fetch_optional(pool)
    .await
    .map_err(|_| AuthError::Unavailable)?
    .ok_or(AuthError::Forbidden)
}

fn validate_endpoint(connection: &Connection) -> Result<&str, AuthError> {
    let endpoint = connection
        .endpoint
        .as_deref()
        .ok_or(AuthError::BadRequest)?;
    let parsed = reqwest::Url::parse(endpoint).map_err(|_| AuthError::BadRequest)?;
    if !matches!(parsed.scheme(), "http" | "https")
        || parsed.username() != ""
        || parsed.password().is_some()
    {
        return Err(AuthError::BadRequest);
    }
    Ok(endpoint)
}

async fn request_webdav(
    endpoint: &str,
    path: Option<&str>,
) -> Result<Vec<RemoteEntry>, &'static str> {
    let endpoint = if let Some(path) = path {
        let mut url = reqwest::Url::parse(endpoint).map_err(|_| "invalid_endpoint")?;
        let joined = format!(
            "{}/{}",
            url.path().trim_end_matches('/'),
            path.trim_start_matches('/')
        );
        url.set_path(&joined);
        url
    } else {
        reqwest::Url::parse(endpoint).map_err(|_| "invalid_endpoint")?
    };
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(false)
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| "client_unavailable")?;
    let response = client
        .request(
            Method::from_bytes(b"PROPFIND").map_err(|_| "method_invalid")?,
            endpoint,
        )
        .header("Depth", "1")
        .header("Content-Length", "0")
        .send()
        .await
        .map_err(|_| "remote_unavailable")?;
    if !response.status().is_success() && response.status().as_u16() != 207 {
        return Err("remote_http_error");
    }
    let body = response.bytes().await.map_err(|_| "remote_body_error")?;
    if body.len() > MAX_BODY {
        return Err("remote_body_too_large");
    }
    Ok(parse_hrefs(&body))
}

fn parse_hrefs(body: &[u8]) -> Vec<RemoteEntry> {
    let text = String::from_utf8_lossy(body);
    let mut entries = Vec::new();
    let mut cursor = text.as_ref();
    while entries.len() < MAX_ENTRIES {
        let Some(start) = cursor.find("<d:href>").or_else(|| cursor.find("<href>")) else {
            break;
        };
        let after = &cursor[start..];
        let Some(open_end) = after.find('>') else {
            break;
        };
        let Some(close) = after[open_end + 1..].find('<') else {
            break;
        };
        let href = after[open_end + 1..open_end + 1 + close].trim();
        if !href.is_empty() {
            let name = href
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or(href)
                .to_owned();
            entries.push(RemoteEntry {
                href: href.to_owned(),
                name,
                collection: href.ends_with('/'),
            });
        }
        cursor = &after[open_end + 1 + close + 1..];
    }
    entries
}

async fn update_status(pool: &sqlx::PgPool, id: Uuid, status: &str, error: Option<&str>) {
    let _ = sqlx::query("UPDATE media_source_connections SET status=$2,last_error_code=$3,updated_at=clock_timestamp() WHERE id=$1")
        .bind(id).bind(status).bind(error).execute(pool).await;
}

async fn probe_connection(
    State(state): State<AppState>,
    context: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let connection = connection(&state.pool, &context, id).await?;
    let result = match connection.kind.as_str() {
        "webdav" => request_webdav(validate_endpoint(&connection)?, None)
            .await
            .map(|entries| json!({"entries": entries})),
        "strm" => Ok(json!({"entries": [], "mode": "reference-only"})),
        "google_drive" => Err("oauth_required"),
        _ => Err("unsupported_kind"),
    };
    match result {
        Ok(value) => {
            update_status(&state.pool, id, "online", None).await;
            Ok((StatusCode::OK, Json(json!({"ConnectionId": id, "Kind": connection.kind, "Status":"online", "Result": value}))).into_response())
        }
        Err(code) => {
            update_status(&state.pool, id, "error", Some(code)).await;
            Ok((StatusCode::OK, Json(json!({"ConnectionId": id, "Kind": connection.kind, "Status":"error", "ErrorCode":code}))).into_response())
        }
    }
}

async fn proxy_media(
    State(state): State<AppState>,
    context: AuthContext,
    Path((id, tail)): Path<(Uuid, String)>,
    headers: axum::http::HeaderMap,
) -> Result<Response, AuthError> {
    context.require_user(context.user_id)?;
    let connection = connection(&state.pool, &context, id).await?;
    if connection.kind != "webdav" {
        return Err(AuthError::BadRequest);
    }
    let endpoint = validate_endpoint(&connection)?;
    let mut url = reqwest::Url::parse(endpoint).map_err(|_| AuthError::BadRequest)?;
    url.set_path(&format!(
        "{}/{}",
        url.path().trim_end_matches('/'),
        tail.trim_start_matches('/')
    ));
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| AuthError::Unavailable)?;
    let mut request = client.get(url);
    if let Some(range) = headers
        .get(axum::http::header::RANGE)
        .and_then(|value| value.to_str().ok())
    {
        request = request.header(reqwest::header::RANGE, range);
    }
    let response = request.send().await.map_err(|_| AuthError::Unavailable)?;
    let status = response.status();
    if !status.is_success() && status != reqwest::StatusCode::PARTIAL_CONTENT {
        return Err(AuthError::Unavailable);
    }
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_owned();
    let body = response.bytes().await.map_err(|_| AuthError::Unavailable)?;
    if body.len() > 64 * 1024 * 1024 {
        return Err(AuthError::Unavailable);
    }
    let mut output = Response::new(body.into());
    *output.status_mut() = StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    output.headers_mut().insert(
        axum::http::header::CONTENT_TYPE,
        content_type
            .parse()
            .unwrap_or_else(|_| "application/octet-stream".parse().unwrap()),
    );
    Ok(output)
}

async fn list_entries(
    State(state): State<AppState>,
    context: AuthContext,
    Path(id): Path<Uuid>,
    Query(query): Query<EntryQuery>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let connection = connection(&state.pool, &context, id).await?;
    if connection.kind != "webdav" {
        return Err(AuthError::BadRequest);
    }
    let endpoint = validate_endpoint(&connection)?;
    let entries = request_webdav(endpoint, query.path.as_deref())
        .await
        .map_err(|_| AuthError::Unavailable)?;
    Ok((
        StatusCode::OK,
        Json(json!({"ConnectionId":id,"Entries":entries})),
    )
        .into_response())
}
