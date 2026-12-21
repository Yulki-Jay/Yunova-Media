//! Playback source selection for the Yunova API and Emby compatibility layer.
use std::{collections::HashMap, path::PathBuf};

use axum::{
    Json, Router,
    extract::{Path, Query, State, rejection::JsonRejection},
    http::StatusCode,
    response::Response,
    routing::get,
};
use serde::Deserialize;
use serde_json::json;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::{
    AppState,
    auth::{AuthContext, AuthError},
};

use super::response;
use std::{
    sync::{Arc, OnceLock},
    time::Duration,
};
use tokio::sync::Semaphore;

const MAX_CONCURRENT_PLAYBACK_INFO: usize = 16;
const WAIT: Duration = Duration::from_millis(200);
static PLAYBACK_SLOTS: OnceLock<Arc<Semaphore>> = OnceLock::new();
fn slots() -> &'static Arc<Semaphore> {
    PLAYBACK_SLOTS.get_or_init(|| Arc::new(Semaphore::new(MAX_CONCURRENT_PLAYBACK_INFO)))
}
async fn acquire_slot() -> Result<tokio::sync::OwnedSemaphorePermit, AuthError> {
    tokio::time::timeout(WAIT, slots().clone().acquire_owned())
        .await
        .map_err(|_| AuthError::RateLimited)?
        .map_err(|_| AuthError::Unavailable)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct PlaybackInfoRequest {
    #[serde(default = "enabled")]
    pub enable_direct_play: bool,
    #[serde(default = "enabled")]
    pub enable_direct_stream: bool,
    #[serde(default)]
    pub enable_transcoding: bool,
    #[serde(default)]
    pub is_playback: bool,
    #[serde(default)]
    pub auto_open_live_stream: bool,
    pub user_id: Option<Uuid>,
    pub media_source_id: Option<Uuid>,
    pub start_time_ticks: Option<i64>,
    pub max_streaming_bitrate: Option<i64>,
    pub audio_stream_index: Option<i32>,
    pub subtitle_stream_index: Option<i32>,
    pub duration_ticks: Option<i64>,
}
fn enabled() -> bool {
    true
}

pub fn versioned_routes() -> Router<AppState> {
    Router::new().route(
        "/api/v1/playback/items/{item_id}",
        get(yunova_playback_info),
    )
}
pub fn emby_routes() -> Router<AppState> {
    Router::new().route(
        "/Items/{Id}/PlaybackInfo",
        get(emby_get_playback_info).post(emby_post_playback_info),
    )
}

#[derive(Debug, FromRow)]
struct Source {
    item_id: Uuid,
    version_id: Uuid,
    relative_path: String,
    canonical_root: String,
    size_bytes: i64,
    duration_ms: Option<i64>,
    video_codec: Option<String>,
    audio_codec: Option<String>,
    width: Option<i32>,
    height: Option<i32>,
}

async fn select_source(
    pool: &PgPool,
    context: &AuthContext,
    item_id: Uuid,
    version_id: Option<Uuid>,
) -> Result<Source, AuthError> {
    sqlx::query_as("SELECT i.id AS item_id,v.id AS version_id,v.relative_path,s.canonical_root,v.size_bytes,v.duration_ms,v.video_codec,v.audio_codec,v.width,v.height FROM media_versions v JOIN media_sources s ON s.id=v.source_id JOIN media_items i ON i.id=v.item_id AND i.server_id=s.server_id WHERE i.id=$1 AND i.server_id=$2 AND v.status='available' AND v.file_kind='video' AND ($3::uuid IS NULL OR v.id=$3) ORDER BY v.id LIMIT 1")
        .bind(item_id).bind(context.server_id).bind(version_id).fetch_optional(pool).await.map_err(|_| AuthError::Unavailable)?.ok_or(AuthError::Forbidden)
}

fn supports_direct_play(source: &Source) -> bool {
    source.video_codec.as_deref() == Some("h264")
        && source
            .audio_codec
            .as_deref()
            .is_none_or(|codec| codec == "aac")
}

async fn yunova_playback_info(
    State(state): State<AppState>,
    context: AuthContext,
    Path(item_id): Path<Uuid>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, AuthError> {
    let version_id = query
        .get("versionId")
        .map(|value| Uuid::parse_str(value).map_err(|_| AuthError::BadRequest))
        .transpose()?;
    let source = select_source(&state.pool, &context, item_id, version_id).await?;
    let _slot = acquire_slot().await?;
    Ok(response(
        json!({"MediaSourceId":source.version_id,"RunTimeTicks":source.duration_ms.unwrap_or(0).saturating_mul(10_000),"SupportsDirectPlay":supports_direct_play(&source)}),
        StatusCode::OK,
    ))
}

async fn emby_get_playback_info(
    State(state): State<AppState>,
    context: AuthContext,
    Path(item_id): Path<Uuid>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, AuthError> {
    let requested = query
        .get("UserId")
        .map(|value| Uuid::parse_str(value).map_err(|_| AuthError::BadRequest))
        .transpose()?;
    let requested = requested.ok_or(AuthError::BadRequest)?;
    if requested != context.user_id {
        return Err(AuthError::Forbidden);
    }
    let target = AuthContext {
        user_id: requested,
        ..context.clone()
    };
    let source = select_source(&state.pool, &target, item_id, None).await?;
    let _slot = acquire_slot().await?;
    emby_response(&state.pool, &target, source, false).await
}

async fn emby_post_playback_info(
    State(state): State<AppState>,
    context: AuthContext,
    Path(item_id): Path<Uuid>,
    body: Result<Json<PlaybackInfoRequest>, JsonRejection>,
) -> Result<Response, AuthError> {
    let request = body.map_err(|_| AuthError::BadRequest)?.0;
    if request.duration_ticks.is_some_and(|ticks| ticks < 0)
        || request.start_time_ticks.is_some_and(|ticks| ticks < 0)
        || request
            .max_streaming_bitrate
            .is_some_and(|bitrate| bitrate <= 0)
        || request.audio_stream_index.is_some_and(|index| index < 0)
        || request.subtitle_stream_index.is_some_and(|index| index < 0)
    {
        return Err(AuthError::BadRequest);
    }
    if request
        .user_id
        .is_some_and(|user_id| user_id != context.user_id)
    {
        return Err(AuthError::Forbidden);
    }
    let target = AuthContext {
        user_id: request.user_id.unwrap_or(context.user_id),
        ..context.clone()
    };
    let source = select_source(&state.pool, &target, item_id, request.media_source_id).await?;
    let _slot = acquire_slot().await?;
    let direct_play = request.enable_direct_play && supports_direct_play(&source);
    let direct_stream = request.enable_direct_stream && supports_direct_play(&source);
    if direct_play || direct_stream {
        return emby_response(&state.pool, &target, source, request.is_playback).await;
    }
    if request.enable_transcoding || request.auto_open_live_stream {
        return Ok(response(
            json!({"ErrorCode":"NoCompatibleStream","MediaSources":[],"PlaySessionId":null}),
            StatusCode::OK,
        ));
    }
    Ok(response(
        json!({"ErrorCode":"NoCompatibleStream","MediaSources":[],"PlaySessionId":null}),
        StatusCode::OK,
    ))
}

async fn emby_response(
    pool: &PgPool,
    context: &AuthContext,
    source: Source,
    create_session: bool,
) -> Result<Response, AuthError> {
    let play_session_id = create_session.then(|| Uuid::new_v4().to_string());
    if let Some(play_session_id) = play_session_id.as_deref() {
        let session_id = Uuid::new_v4();
        let mut tx = pool.begin().await.map_err(|_| AuthError::Unavailable)?;
        sqlx::query("INSERT INTO playback_sessions(id,server_id,user_id,device_id,item_id,version_id,duration_ms) VALUES($1,$2,$3,$4,$5,$6,$7)")
        .bind(session_id)
        .bind(context.server_id)
        .bind(context.user_id)
        .bind(context.device_id)
        .bind(source.item_id)
        .bind(source.version_id)
        .bind(source.duration_ms.unwrap_or(0))
        .execute(&mut *tx)
        .await
        .map_err(|_| AuthError::Unavailable)?;
        sqlx::query("INSERT INTO playback_session_aliases(server_id,user_id,device_id,play_session_id,session_id) VALUES($1,$2,$3,$4,$5)")
            .bind(context.server_id)
            .bind(context.user_id)
            .bind(context.device_id)
            .bind(play_session_id)
            .bind(session_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| AuthError::Unavailable)?;
        tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    }
    let path = PathBuf::from(&source.canonical_root).join(&source.relative_path);
    let mut streams = Vec::new();
    if let Some(codec) = source.video_codec.as_ref() {
        streams.push(json!({"Type":"Video","Codec":codec,"Index":0,"Width":source.width,"Height":source.height,"IsDefault":true}));
    }
    if let Some(codec) = source.audio_codec.as_ref() {
        streams.push(json!({"Type":"Audio","Codec":codec,"Index":0,"IsDefault":true}));
    }
    let direct = supports_direct_play(&source);
    let uri = format!("/api/v1/playback/stream/{}", source.version_id);
    Ok(response(
        json!({"MediaSources":[{"Id":source.version_id,"Path":uri,"Protocol":"Http","EncoderProtocol":"Http","Type":"Default","Name":path.file_name().and_then(|v|v.to_str()).unwrap_or("Media"),"Container":path.extension().and_then(|value|value.to_str()).unwrap_or(""),"Formats":[path.extension().and_then(|value|value.to_str()).unwrap_or("")],"Size":source.size_bytes,"RunTimeTicks":source.duration_ms.unwrap_or(0).saturating_mul(10_000),"IsRemote":false,"DefaultAudioStreamIndex":if source.audio_codec.is_some(){Some(0)}else{None},"DefaultSubtitleStreamIndex":null,"SupportsDirectPlay":direct,"SupportsDirectStream":true,"SupportsTranscoding":false,"MediaStreams":streams}],"PlaySessionId":play_session_id}),
        StatusCode::OK,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn direct_play_requires_known_compatible_codecs() {
        let make = |video: Option<&str>, audio: Option<&str>| Source {
            item_id: Uuid::nil(),
            version_id: Uuid::nil(),
            relative_path: String::new(),
            canonical_root: String::new(),
            size_bytes: 0,
            duration_ms: None,
            video_codec: video.map(str::to_owned),
            audio_codec: audio.map(str::to_owned),
            width: None,
            height: None,
        };
        assert!(supports_direct_play(&make(Some("h264"), Some("aac"))));
        assert!(!supports_direct_play(&make(None, Some("aac"))));
        assert!(!supports_direct_play(&make(Some("hevc"), Some("aac"))));
    }
    #[test]
    fn playback_info_request_defaults_direct_play_but_not_transcoding() {
        let request: PlaybackInfoRequest = serde_json::from_str("{}").unwrap();
        assert!(request.enable_direct_play);
        assert!(request.enable_direct_stream);
        assert!(!request.enable_transcoding);
    }
}
