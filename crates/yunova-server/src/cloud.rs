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
    changes: Vec<DriveChange>,
}

#[derive(Debug, serde::Deserialize)]
struct DriveChange {
    file_id: String,
    removed: Option<bool>,
    file: Option<DriveChangeFile>,
}

#[derive(Debug, serde::Deserialize)]
struct DriveChangeFile {
    id: String,
    name: Option<String>,
    mime_type: Option<String>,
    size: Option<String>,
    modified_time: Option<String>,
    trashed: Option<bool>,
}

#[derive(Debug, serde::Deserialize)]
struct DriveFilesResponse {
    next_page_token: Option<String>,
    incomplete_search: Option<bool>,
    files: Vec<DriveFile>,
}

#[derive(Debug, serde::Deserialize)]
struct DriveFile {
    id: String,
    name: String,
    mime_type: Option<String>,
    size: Option<String>,
    modified_time: Option<String>,
    trashed: Option<bool>,
}

#[derive(Debug, Clone)]
struct DriveIndexFile {
    id: String,
    name: String,
    title: String,
    size: i64,
    mtime_ns: i64,
    file_kind: &'static str,
    removed: bool,
}

fn drive_index_file(
    id: &str,
    name: &str,
    size: Option<&str>,
    modified: Option<&str>,
    removed: bool,
) -> Option<DriveIndexFile> {
    if id.is_empty()
        || id.len() > 512
        || name.is_empty()
        || name.len() > 1024
        || name.chars().any(char::is_control)
    {
        return None;
    }
    let extension = name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase());
    let file_kind = match extension.as_deref() {
        Some(
            "mp4" | "mkv" | "avi" | "mov" | "m4v" | "webm" | "ts" | "m2ts" | "mpg" | "mpeg" | "flv"
            | "wmv" | "3gp",
        ) => "video",
        Some("srt" | "ass" | "ssa" | "vtt") => "subtitle",
        _ => return None,
    };
    let size = size
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|value| *value >= 0)
        .unwrap_or(0);
    let mtime_ns = modified
        .and_then(|value| {
            time::OffsetDateTime::parse(value, &time::format_description::well_known::Rfc3339).ok()
        })
        .map(|value| value.unix_timestamp_nanos().clamp(0, i64::MAX as i128) as i64)
        .unwrap_or(0);
    let title = name
        .rsplit_once('.')
        .map(|(stem, _)| stem)
        .unwrap_or(name)
        .to_owned();
    Some(DriveIndexFile {
        id: id.to_owned(),
        name: name.to_owned(),
        title,
        size,
        mtime_ns,
        file_kind,
        removed,
    })
}

fn drive_item_id(connection_id: Uuid, file_id: &str) -> Uuid {
    use sha2::Digest;
    let mut hash = sha2::Sha256::new();
    hash.update(connection_id.as_bytes());
    hash.update([0]);
    hash.update(file_id.as_bytes());
    let digest = hash.finalize();
    let mut bytes = [0_u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes)
}

async fn persist_drive_files(
    pool: &sqlx::PgPool,
    server_id: Uuid,
    connection_id: Uuid,
    source_id: Uuid,
    files: &[DriveIndexFile],
) -> Result<(), AuthError> {
    for batch in files.chunks(128) {
        let mut tx = pool.begin().await.map_err(|_| AuthError::Unavailable)?;
        for file in batch {
            let path = format!("{}/{}", file.id, file.name);
            if path.len() > 4096 {
                return Err(AuthError::BadRequest);
            }
            if file.removed {
                sqlx::query("UPDATE media_versions SET status='missing',updated_at=clock_timestamp() WHERE source_id=$1 AND relative_path LIKE $2")
                    .bind(source_id).bind(format!("{}/%",file.id)).execute(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
                sqlx::query("INSERT INTO drive_change_tombstones(connection_id,file_id) VALUES($1,$2) ON CONFLICT(connection_id,file_id) DO UPDATE SET removed_at=clock_timestamp()")
                    .bind(connection_id).bind(&file.id).execute(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
                continue;
            }
            sqlx::query("UPDATE media_versions SET status='missing',updated_at=clock_timestamp() WHERE source_id=$1 AND relative_path LIKE $2 AND relative_path<>$3 AND status<>'missing'")
                .bind(source_id).bind(format!("{}/%", file.id)).bind(&path).execute(&mut *tx).await.map_err(|_| AuthError::Unavailable)?;
            let item_id = if file.file_kind == "video" {
                Some(drive_item_id(connection_id, &file.id))
            } else {
                None
            };
            if let Some(item_id) = item_id {
                sqlx::query("INSERT INTO media_items(id,server_id,title,media_type) VALUES($1,$2,$3,'video') ON CONFLICT(id) DO UPDATE SET title=EXCLUDED.title,updated_at=clock_timestamp()")
                .bind(item_id).bind(server_id).bind(&file.title).execute(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
            }
            let reference = if file.file_kind == "video" {
                Some(format!("yunova-drive://{}/{}", connection_id, file.id))
            } else {
                None
            };
            sqlx::query("INSERT INTO media_versions(id,item_id,source_id,relative_path,file_kind,size_bytes,mtime_ns,status,probe_status,reference_uri) VALUES($1,$2,$3,$4,$5,$6,$7,'available',CASE WHEN $8::text IS NULL THEN 'pending' ELSE 'unavailable' END,$8) ON CONFLICT(source_id,relative_path) DO UPDATE SET item_id=COALESCE(EXCLUDED.item_id,media_versions.item_id),size_bytes=EXCLUDED.size_bytes,mtime_ns=EXCLUDED.mtime_ns,status='available',probe_status=CASE WHEN EXCLUDED.reference_uri IS NULL THEN 'pending' ELSE 'unavailable' END,reference_uri=EXCLUDED.reference_uri,updated_at=clock_timestamp()")
                .bind(Uuid::new_v4()).bind(item_id).bind(source_id).bind(&path).bind(file.file_kind).bind(file.size).bind(file.mtime_ns).bind(reference).execute(&mut *tx).await.map_err(|_|AuthError::Unavailable)?;
            sqlx::query(
                "DELETE FROM drive_change_tombstones WHERE connection_id=$1 AND file_id=$2",
            )
            .bind(connection_id)
            .bind(&file.id)
            .execute(&mut *tx)
            .await
            .map_err(|_| AuthError::Unavailable)?;
        }
        tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    }
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "PascalCase")]
struct DriveSyncResult {
    connection_id: Uuid,
    status: &'static str,
    change_count: usize,
    drive_files_seen: usize,
    cursor_updated: bool,
}

async fn sync_drive_core(
    pool: &sqlx::PgPool,
    server_id: Uuid,
    id: Uuid,
) -> Result<DriveSyncResult, AuthError> {
    let row: Option<(String, serde_json::Value, Option<String>, Option<String>, Option<String>, Option<String>)> = sqlx::query_as("SELECT kind,config,credential_ciphertext,oauth_state,drive_page_token,client_secret_ciphertext FROM media_source_connections WHERE id=$1 AND server_id=$2")
        .bind(id).bind(server_id).fetch_optional(pool).await.map_err(|_| AuthError::Unavailable)?;
    let Some((
        kind,
        config,
        encrypted_refresh,
        _oauth_state,
        saved_page_token,
        encrypted_client_secret,
    )) = row
    else {
        return Err(AuthError::Forbidden);
    };
    if kind != "google_drive" {
        return Err(AuthError::BadRequest);
    }
    let refresh_token =
        decrypt_credential_value(encrypted_refresh.as_deref())?.ok_or(AuthError::Unauthorized)?;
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
    let token_response = client
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("client_id", client_id),
            ("client_secret", client_secret.as_str()),
            ("refresh_token", refresh_token.as_str()),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if !token_response.status().is_success() {
        update_status(pool, id, "error", Some("oauth_refresh_failed")).await;
        return Err(AuthError::Unavailable);
    }
    let refreshed: DriveTokenResponse = token_response
        .json()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if refreshed.access_token.is_empty() || refreshed.access_token.len() > 8192 {
        return Err(AuthError::Unavailable);
    }
    let is_initial_sync = saved_page_token.is_none();
    let seed = if let Some(token) = saved_page_token.clone() {
        token
    } else {
        let response = client
            .get("https://www.googleapis.com/drive/v3/changes/startPageToken")
            .bearer_auth(&refreshed.access_token)
            .send()
            .await
            .map_err(|_| AuthError::Unavailable)?;
        if !response.status().is_success() {
            return Err(AuthError::Unavailable);
        }
        response
            .json::<DriveStartPageToken>()
            .await
            .map_err(|_| AuthError::Unavailable)?
            .start_page_token
    };
    let mut current_token = seed;
    let mut final_cursor = None::<String>;
    let mut changes = Vec::<DriveIndexFile>::new();
    for _ in 0..100 {
        let response = client
            .get("https://www.googleapis.com/drive/v3/changes")
            .bearer_auth(&refreshed.access_token)
            .query(&[
                ("pageToken", current_token.as_str()),
                ("pageSize", "1000"),
                ("includeRemoved", "true"),
                ("supportsAllDrives", "true"),
                ("includeItemsFromAllDrives", "true"),
            ])
            .send()
            .await
            .map_err(|_| AuthError::Unavailable)?;
        if !response.status().is_success() {
            return Err(AuthError::Unavailable);
        }
        let page: DriveChangesResponse =
            response.json().await.map_err(|_| AuthError::Unavailable)?;
        let page_start = page.new_start_page_token.clone();
        for change in page.changes {
            if change.file_id.is_empty() || change.file_id.len() > 512 {
                return Err(AuthError::Unavailable);
            }
            let removed = change.removed == Some(true)
                || change
                    .file
                    .as_ref()
                    .is_some_and(|file| file.trashed == Some(true));
            if removed {
                sqlx::query("INSERT INTO drive_change_tombstones(connection_id,file_id) VALUES($1,$2) ON CONFLICT(connection_id,file_id) DO UPDATE SET removed_at=clock_timestamp()")
                    .bind(id).bind(&change.file_id).execute(pool).await.map_err(|_|AuthError::Unavailable)?;
            }
            if let Some(file) = change.file.as_ref() {
                if file
                    .mime_type
                    .as_deref()
                    .is_some_and(|mime| mime.starts_with("application/vnd.google-apps."))
                {
                    continue;
                }
                if let Some(name) = file.name.as_deref() {
                    if let Some(indexed) = drive_index_file(
                        &change.file_id,
                        name,
                        file.size.as_deref(),
                        file.modified_time.as_deref(),
                        removed,
                    ) {
                        changes.push(indexed);
                    }
                }
            }
        }
        if let Some(next) = page.next_page_token {
            current_token = next;
            continue;
        }
        final_cursor = page_start;
        break;
    }
    let Some(final_cursor) = final_cursor else {
        return Err(AuthError::RateLimited);
    };
    let mut files_seen = changes.len();
    if is_initial_sync {
        let mut full_files = Vec::<DriveIndexFile>::new();
        let mut files_cursor = None::<String>;
        for _ in 0..100 {
            let mut request = client.get("https://www.googleapis.com/drive/v3/files").bearer_auth(&refreshed.access_token).query(&[("pageSize","1000"),("q","trashed=false"),("fields","nextPageToken,incompleteSearch,files(id,name,mimeType,size,modifiedTime,trashed)"),("supportsAllDrives","true"),("includeItemsFromAllDrives","true")]);
            if let Some(cursor) = files_cursor.as_deref() {
                request = request.query(&[("pageToken", cursor)]);
            }
            let response = request.send().await.map_err(|_| AuthError::Unavailable)?;
            if !response.status().is_success() {
                return Err(AuthError::Unavailable);
            }
            let page: DriveFilesResponse =
                response.json().await.map_err(|_| AuthError::Unavailable)?;
            if page.incomplete_search == Some(true) {
                return Err(AuthError::Unavailable);
            }
            for file in page.files {
                if file.trashed != Some(true)
                    && file
                        .mime_type
                        .as_deref()
                        .is_none_or(|mime| !mime.starts_with("application/vnd.google-apps."))
                {
                    if let Some(indexed) = drive_index_file(
                        &file.id,
                        &file.name,
                        file.size.as_deref(),
                        file.modified_time.as_deref(),
                        false,
                    ) {
                        full_files.push(indexed);
                    }
                }
            }
            files_cursor = page.next_page_token;
            if files_cursor.is_none() {
                break;
            }
        }
        if files_cursor.is_some() {
            return Err(AuthError::RateLimited);
        }
        files_seen = full_files.len();
        changes = full_files;
    }
    let source_id: Uuid = sqlx::query_scalar("INSERT INTO media_sources(id,server_id,root_path,canonical_root,connection_id,status) VALUES($1,$2,$3,$3,$4,'online') ON CONFLICT(server_id,canonical_root) DO UPDATE SET connection_id=EXCLUDED.connection_id,status='online',updated_at=clock_timestamp() RETURNING id")
        .bind(Uuid::new_v4()).bind(server_id).bind(format!("drive://{id}")).bind(id).fetch_one(pool).await.map_err(|_|AuthError::Unavailable)?;
    persist_drive_files(pool, server_id, id, source_id, &changes).await?;
    sqlx::query("UPDATE media_source_connections SET drive_page_token=NULL,drive_sync_cursor=$3,status='online',last_error_code=NULL,updated_at=clock_timestamp() WHERE id=$1 AND server_id=$2")
        .bind(id).bind(server_id).bind(&final_cursor).execute(pool).await.map_err(|_|AuthError::Unavailable)?;
    let _ = (refreshed.expires_in, refreshed.refresh_token);
    Ok(DriveSyncResult {
        connection_id: id,
        status: "online",
        change_count: changes.len(),
        drive_files_seen: files_seen,
        cursor_updated: true,
    })
}

async fn sync_drive(
    State(state): State<AppState>,
    context: AuthContext,
    Path(id): Path<Uuid>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let result = sync_drive_core(&state.pool, context.server_id, id).await?;
    let _ = crate::tasks::enqueue(
        &state.pool,
        "media.drive.sync",
        json!({"connection_id":id}),
        Some(&format!("drive-sync:{}", id)),
        crate::tasks::EnqueueOptions {
            priority: 5,
            available_at: Some(time::OffsetDateTime::now_utc() + time::Duration::minutes(15)),
            ..Default::default()
        },
    )
    .await;
    Ok((StatusCode::OK, Json(result)).into_response())
}

pub(crate) async fn sync_drive_task(
    pool: &sqlx::PgPool,
    task: &crate::tasks::Task,
    worker: &str,
) -> Result<(), &'static str> {
    let id = task
        .payload
        .get("connection_id")
        .and_then(serde_json::Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
        .ok_or("drive_invalid_payload")?;
    let server_id: Uuid = sqlx::query_scalar(
        "SELECT server_id FROM media_source_connections WHERE id=$1 AND kind='google_drive'",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(|_| "drive_connection_missing")?
    .ok_or("drive_connection_missing")?;
    let _ = sync_drive_core(pool, server_id, id)
        .await
        .map_err(|_| "drive_sync_failed")?;
    if !crate::tasks::complete_attempt(pool, task.id, worker, task.attempts)
        .await
        .map_err(|_| "drive_task_complete_failed")?
    {
        return Err("drive_task_lease_lost");
    }
    Ok(())
}

pub(crate) async fn stream_drive_file(
    pool: &sqlx::PgPool,
    server_id: Uuid,
    connection_id: Uuid,
    file_id: &str,
    method: reqwest::Method,
    headers: &axum::http::HeaderMap,
) -> Result<Response, AuthError> {
    if file_id.is_empty()
        || file_id.len() > 512
        || !file_id
            .chars()
            .all(|value| value.is_ascii_alphanumeric() || matches!(value, '-' | '_'))
    {
        return Err(AuthError::Forbidden);
    }
    let row: Option<(String, Option<String>, serde_json::Value)> = sqlx::query_as(
        "SELECT kind,credential_ciphertext,config FROM media_source_connections WHERE id=$1 AND server_id=$2",
    )
    .bind(connection_id)
    .bind(server_id)
    .fetch_optional(pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let Some((kind, encrypted_refresh, config)) = row else {
        return Err(AuthError::Forbidden);
    };
    if kind != "google_drive" {
        return Err(AuthError::Forbidden);
    }
    let refresh =
        decrypt_credential_value(encrypted_refresh.as_deref())?.ok_or(AuthError::Unauthorized)?;
    let client_id = config
        .get("clientId")
        .and_then(serde_json::Value::as_str)
        .ok_or(AuthError::Unavailable)?;
    let client_secret_ciphertext: Option<String> = sqlx::query_scalar("SELECT client_secret_ciphertext FROM media_source_connections WHERE id=$1 AND server_id=$2")
        .bind(connection_id).bind(server_id).fetch_one(pool).await.map_err(|_| AuthError::Unavailable)?;
    let client_secret =
        decrypt_credential_value(client_secret_ciphertext.as_deref())?.unwrap_or_default();
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(false)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| AuthError::Unavailable)?;
    let token = client
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("client_id", client_id),
            ("client_secret", client_secret.as_str()),
            ("refresh_token", refresh.as_str()),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    if !token.status().is_success() {
        return Err(AuthError::Unavailable);
    }
    let token: DriveTokenResponse = token.json().await.map_err(|_| AuthError::Unavailable)?;
    if token.access_token.is_empty() || token.access_token.len() > 8192 {
        return Err(AuthError::Unavailable);
    }
    let file_url = reqwest::Url::parse(&format!(
        "https://www.googleapis.com/drive/v3/files/{file_id}?alt=media"
    ))
    .map_err(|_| AuthError::Unavailable)?;
    let mut request = if method == reqwest::Method::HEAD {
        client.head(file_url)
    } else {
        client.get(file_url)
    };
    request = request.bearer_auth(token.access_token);
    if let Some(range) = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok())
    {
        request = request.header(reqwest::header::RANGE, range);
    }
    let upstream = request.send().await.map_err(|_| AuthError::Unavailable)?;
    if !upstream.status().is_success() && upstream.status() != reqwest::StatusCode::PARTIAL_CONTENT
    {
        return Err(AuthError::Unavailable);
    }
    let status =
        StatusCode::from_u16(upstream.status().as_u16()).map_err(|_| AuthError::Unavailable)?;
    let content_type = upstream
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("application/octet-stream")
        .to_owned();
    let content_range = upstream
        .headers()
        .get(reqwest::header::CONTENT_RANGE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let content_length = upstream
        .headers()
        .get(reqwest::header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let body = if method == reqwest::Method::HEAD {
        Body::empty()
    } else {
        Body::from_stream(
            upstream
                .bytes_stream()
                .map(|result| result.map_err(|_| std::io::Error::other("Drive stream failed"))),
        )
    };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&content_type)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    response
        .headers_mut()
        .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if let Some(value) = content_range
        .as_deref()
        .and_then(|value| HeaderValue::from_str(value).ok())
    {
        response.headers_mut().insert(header::CONTENT_RANGE, value);
    }
    if let Some(value) = content_length
        .as_deref()
        .and_then(|value| HeaderValue::from_str(value).ok())
    {
        response.headers_mut().insert(header::CONTENT_LENGTH, value);
    }
    Ok(response)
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
