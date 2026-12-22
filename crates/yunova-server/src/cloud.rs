//! M3 remote-source adapters. Credentials are never returned to clients.
use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, aead::Aead};
use quick_xml::{XmlVersion, events::Event, reader::Reader};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::FromRow;
use std::time::Duration;
use tokio_stream::StreamExt;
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
    credential_ciphertext: Option<String>,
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
            get(proxy_connection_media),
        )
        .route(
            "/api/v1/media/remote/{version_id}",
            get(proxy_indexed_version),
        )
        .route(
            "/api/v1/media/connections/{id}/drive/sync",
            axum::routing::post(sync_drive),
        )
}

async fn connection(
    pool: &sqlx::PgPool,
    context: &AuthContext,
    id: Uuid,
) -> Result<Connection, AuthError> {
    sqlx::query_as(
        "SELECT kind,endpoint,credential_ciphertext,config FROM media_source_connections WHERE id=$1 AND server_id=$2",
    )
    .bind(id)
    .bind(context.server_id)
    .fetch_optional(pool)
    .await
    .map_err(|_| AuthError::Unavailable)?
    .ok_or(AuthError::Forbidden)
}

fn credential_key() -> Result<[u8; 32], AuthError> {
    let encoded =
        std::env::var("YUNOVA_CLOUD_CREDENTIAL_KEY").map_err(|_| AuthError::Unavailable)?;
    let bytes = BASE64.decode(encoded).map_err(|_| AuthError::Unavailable)?;
    bytes.try_into().map_err(|_| AuthError::Unavailable)
}

pub(crate) fn decrypt_credential_value(
    ciphertext: Option<&str>,
) -> Result<Option<String>, AuthError> {
    let Some(ciphertext) = ciphertext else {
        return Ok(None);
    };
    let bytes = BASE64
        .decode(ciphertext)
        .map_err(|_| AuthError::Unavailable)?;
    if bytes.len() <= 24 {
        return Err(AuthError::Unavailable);
    }
    let key = credential_key()?;
    let cipher = XChaCha20Poly1305::new((&key).into());
    let nonce: &[u8; 24] = bytes[..24].try_into().map_err(|_| AuthError::Unavailable)?;
    let plaintext = cipher
        .decrypt(nonce.into(), &bytes[24..])
        .map_err(|_| AuthError::Unavailable)?;
    String::from_utf8(plaintext)
        .map(Some)
        .map_err(|_| AuthError::Unavailable)
}

fn decrypt_credential(connection: &Connection) -> Result<Option<String>, AuthError> {
    decrypt_credential_value(connection.credential_ciphertext.as_deref())
}

fn basic_authorization(credential: &str) -> String {
    format!("Basic {}", BASE64.encode(credential.as_bytes()))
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
    credential: Option<String>,
) -> Result<Vec<RemoteEntry>, &'static str> {
    let endpoint = build_remote_url(endpoint, path)?;
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(false)
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|_| "client_unavailable")?;
    let mut request = client
        .request(
            Method::from_bytes(b"PROPFIND").map_err(|_| "method_invalid")?,
            endpoint,
        )
        .header("Depth", "1");
    if let Some(credential) = credential {
        request = request.header("Authorization", basic_authorization(&credential));
    }
    let response = request
        .header("Content-Length", "0")
        .send()
        .await
        .map_err(|_| "remote_unavailable")?;
    if !response.status().is_success() && response.status().as_u16() != 207 {
        return Err("remote_http_error");
    }
    let mut body = Vec::new();
    let mut stream = response.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|_| "remote_body_error")?;
        if body.len().saturating_add(chunk.len()) > MAX_BODY {
            return Err("remote_body_too_large");
        }
        body.extend_from_slice(&chunk);
    }
    parse_hrefs(&body)
}

fn build_remote_url(endpoint: &str, path: Option<&str>) -> Result<reqwest::Url, &'static str> {
    let mut url = reqwest::Url::parse(endpoint).map_err(|_| "invalid_endpoint")?;
    if let Some(path) = path {
        if path.len() > 4096
            || path.chars().any(char::is_control)
            || path.split('/').any(|segment| segment == "..")
        {
            return Err("invalid_path");
        }
        let joined = format!(
            "{}/{}",
            url.path().trim_end_matches('/'),
            path.trim_start_matches('/')
        );
        url.set_path(&joined);
    }
    Ok(url)
}

fn parse_hrefs(body: &[u8]) -> Result<Vec<RemoteEntry>, &'static str> {
    let mut reader = Reader::from_reader(body);
    reader.config_mut().trim_text(true);
    reader.config_mut().check_end_names = true;
    let mut buffer = Vec::new();
    let mut current: Option<(String, bool)> = None;
    let mut in_response = false;
    let mut in_href = false;
    let mut entries = Vec::new();
    loop {
        let event = match reader.read_event_into(&mut buffer) {
            Ok(event) => event,
            Err(_) => return Err("remote_xml_invalid"),
        };
        match event {
            Event::Start(tag) => {
                let local = tag.local_name().as_ref().to_ascii_lowercase();
                match local.as_str() {
                    "response" if !in_response => {
                        in_response = true;
                        current = Some((String::new(), false));
                    }
                    "href" if in_response => in_href = true,
                    "collection" if in_response => {
                        if let Some((_, collection)) = current.as_mut() {
                            *collection = true;
                        }
                    }
                    _ => {}
                }
            }
            Event::Empty(tag) => {
                if in_response && tag.local_name().as_ref().eq_ignore_ascii_case("collection") {
                    if let Some((_, collection)) = current.as_mut() {
                        *collection = true;
                    }
                }
            }
            Event::Text(text) if in_href => {
                let value = text.xml_content(XmlVersion::Implicit1_0).into_owned();
                if let Some((href, _)) = current.as_mut() {
                    href.push_str(&value);
                }
                in_href = false;
            }
            Event::End(tag) => {
                let local = tag.local_name().as_ref().to_ascii_lowercase();
                if local == "href" {
                    in_href = false;
                }
                if local == "response" && in_response {
                    if let Some((href, collection)) = current.take() {
                        if !href.is_empty() {
                            let name = href
                                .trim_end_matches('/')
                                .rsplit('/')
                                .next()
                                .unwrap_or(&href)
                                .to_owned();
                            entries.push(RemoteEntry {
                                href,
                                name,
                                collection,
                            });
                        }
                    }
                    in_response = false;
                    if entries.len() >= MAX_ENTRIES {
                        break;
                    }
                }
            }
            Event::DocType(_) => return Err("remote_dtd_rejected"),
            Event::Eof => break,
            _ => {}
        }
        buffer.clear();
    }
    if entries.is_empty() {
        return Err("remote_xml_no_responses");
    }
    Ok(entries)
}

async fn update_status(pool: &sqlx::PgPool, id: Uuid, status: &str, error: Option<&str>) {
    let _ = sqlx::query("UPDATE media_source_connections SET status=$2,last_error_code=$3,updated_at=clock_timestamp() WHERE id=$1")
        .bind(id).bind(status).bind(error).execute(pool).await;
}

#[derive(Debug, serde::Deserialize)]
struct DriveTokenResponse {
    access_token: String,
    expires_in: Option<i64>,
    refresh_token: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct DriveStartPageToken {
    start_page_token: String,
}

#[derive(Debug, serde::Deserialize)]
struct DriveChangesResponse {
    next_page_token: Option<String>,
    new_start_page_token: Option<String>,
    changes: Vec<serde_json::Value>,
}

async fn sync_drive(
    State(state): State<AppState>,
    context: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let row: Option<(String, serde_json::Value, Option<String>, Option<String>, Option<String>, Option<String>)> = sqlx::query_as("SELECT kind,config,credential_ciphertext,oauth_state,drive_page_token,client_secret_ciphertext FROM media_source_connections WHERE id=$1 AND server_id=$2")
        .bind(id).bind(context.server_id).fetch_optional(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    let Some((
        kind,
        config,
        credential_ciphertext,
        _oauth_state,
        drive_page_token,
        encrypted_client_secret,
    )) = row
    else {
        return Err(AuthError::Forbidden);
    };
    if kind != "google_drive" {
        return Err(AuthError::BadRequest);
    }
    let refresh_token = decrypt_credential_value(credential_ciphertext.as_deref())?
        .ok_or(AuthError::Unauthorized)?;
    let client_id = config
        .get("clientId")
        .and_then(serde_json::Value::as_str)
        .ok_or(AuthError::BadRequest)?;
    let client_secret =
        decrypt_credential_value(encrypted_client_secret.as_deref())?.unwrap_or_default();
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(false)
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|_| AuthError::Unavailable)?;
    let form = [
        ("client_id", client_id),
        ("client_secret", client_secret.as_str()),
        ("refresh_token", refresh_token.as_str()),
        ("grant_type", "refresh_token"),
    ];
    let token_response = client
        .post("https://oauth2.googleapis.com/token")
        .form(&form)
        .send()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if !token_response.status().is_success() {
        update_status(&state.pool, id, "error", Some("oauth_refresh_failed")).await;
        return Err(AuthError::Unavailable);
    }
    let refreshed: DriveTokenResponse = token_response
        .json()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if refreshed.access_token.is_empty() || refreshed.access_token.len() > 8192 {
        return Err(AuthError::Unavailable);
    }
    let page_token = if let Some(cursor) = drive_page_token {
        cursor
    } else {
        let page_response = client
            .get("https://www.googleapis.com/drive/v3/changes/startPageToken")
            .bearer_auth(&refreshed.access_token)
            .send()
            .await
            .map_err(|_| AuthError::Unavailable)?;
        if !page_response.status().is_success() {
            return Err(AuthError::Unavailable);
        }
        page_response
            .json::<DriveStartPageToken>()
            .await
            .map_err(|_| AuthError::Unavailable)?
            .start_page_token
    };
    let changes_response = client
        .get("https://www.googleapis.com/drive/v3/changes")
        .bearer_auth(&refreshed.access_token)
        .query(&[
            ("pageToken", page_token.as_str()),
            ("pageSize", "1000"),
            ("includeRemoved", "true"),
            ("supportsAllDrives", "true"),
            ("includeItemsFromAllDrives", "true"),
        ])
        .send()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if !changes_response.status().is_success() {
        return Err(AuthError::Unavailable);
    }
    let changes: DriveChangesResponse = changes_response
        .json()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let count = i64::try_from(changes.changes.len()).map_err(|_| AuthError::Unavailable)?;
    let next_page = changes.next_page_token.clone();
    let new_start = changes.new_start_page_token.clone();
    let result = sqlx::query("UPDATE media_source_connections SET drive_page_token=$3,drive_sync_cursor=$4,status='online',last_error_code=NULL,updated_at=clock_timestamp() WHERE id=$1 AND server_id=$2")
        .bind(id).bind(context.server_id).bind(next_page).bind(new_start.clone()).execute(&state.pool).await.map_err(|_| AuthError::Unavailable)?;
    if result.rows_affected() != 1 {
        return Err(AuthError::Forbidden);
    }
    let _ = (refreshed.expires_in, refreshed.refresh_token);
    Ok((StatusCode::OK, Json(json!({"ConnectionId":id,"Status":"online","Changed":count,"HasNextPage":changes.next_page_token.is_some(),"HasStartPageToken":new_start.is_some()}))).into_response())
}

async fn probe_connection(
    State(state): State<AppState>,
    context: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let connection = connection(&state.pool, &context, id).await?;
    let result: Result<serde_json::Value, &'static str> = match connection.kind.as_str() {
        "webdav" => {
            let credential = decrypt_credential(&connection).map_err(|_| AuthError::Unavailable)?;
            request_webdav(validate_endpoint(&connection)?, None, credential)
                .await
                .map(|entries| json!({"entries": entries}))
                .map_err(|_| "remote_error")
        }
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

async fn proxy_connection_media(
    State(state): State<AppState>,
    context: AuthContext,
    path: Path<(Uuid, String)>,
    headers: axum::http::HeaderMap,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    proxy_media(State(state), context, path, headers).await
}

async fn proxy_media(
    State(state): State<AppState>,
    context: AuthContext,
    Path((id, tail)): Path<(Uuid, String)>,
    headers: axum::http::HeaderMap,
) -> Result<Response, AuthError> {
    let connection = connection(&state.pool, &context, id).await?;
    if connection.kind != "webdav" {
        return Err(AuthError::BadRequest);
    }
    let endpoint = validate_endpoint(&connection)?;
    let url = build_remote_url(endpoint, Some(&tail)).map_err(|_| AuthError::BadRequest)?;
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(false)
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| AuthError::Unavailable)?;
    let mut request = client.get(url);
    if let Some(credential) = decrypt_credential(&connection)? {
        request = request.header("Authorization", basic_authorization(&credential));
    }
    if let Some(range) = headers
        .get(header::RANGE)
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
    let upstream_range = response
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let upstream_length = response
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let mut downstream =
        Response::new(Body::from_stream(response.bytes_stream().map(|result| {
            result.map_err(|_| std::io::Error::other("remote stream failed"))
        })));
    *downstream.status_mut() =
        StatusCode::from_u16(status.as_u16()).map_err(|_| AuthError::Unavailable)?;
    downstream.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&content_type)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    downstream
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    downstream
        .headers_mut()
        .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    if let Some(value) = upstream_range
        .as_deref()
        .and_then(|value| HeaderValue::from_str(value).ok())
    {
        downstream
            .headers_mut()
            .insert(header::CONTENT_RANGE, value);
    }
    if let Some(value) = upstream_length
        .as_deref()
        .and_then(|value| HeaderValue::from_str(value).ok())
    {
        downstream
            .headers_mut()
            .insert(header::CONTENT_LENGTH, value);
    }
    Ok(downstream)
}

#[derive(Debug, FromRow)]
struct IndexedRemoteVersion {
    connection_id: Uuid,
    relative_path: String,
}

async fn proxy_indexed_version(
    State(state): State<AppState>,
    context: AuthContext,
    Path(version_id): Path<Uuid>,
    headers: axum::http::HeaderMap,
) -> Result<Response, AuthError> {
    let version: IndexedRemoteVersion = sqlx::query_as(
        "SELECT s.connection_id,v.relative_path FROM media_versions v JOIN media_sources s ON s.id=v.source_id JOIN media_source_connections c ON c.id=s.connection_id AND c.server_id=s.server_id WHERE v.id=$1 AND v.status='available' AND s.server_id=$2 AND c.kind='webdav'",
    )
    .bind(version_id)
    .bind(context.server_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?
    .ok_or(AuthError::Forbidden)?;
    proxy_media(
        State(state),
        context,
        Path((version.connection_id, version.relative_path)),
        headers,
    )
    .await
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
    let credential = decrypt_credential(&connection)?;
    let entries = request_webdav(endpoint, query.path.as_deref(), credential)
        .await
        .map_err(|_| AuthError::Unavailable)?;
    Ok((
        StatusCode::OK,
        Json(json!({"ConnectionId":id,"Entries":entries})),
    )
        .into_response())
}
