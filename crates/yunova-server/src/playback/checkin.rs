//! Emby playback check-ins mapped onto Yunova's durable playback sessions.
use crate::{
    AppState,
    auth::{AuthContext, AuthError},
};
use axum::{
    Json, Router,
    extract::{Path, Query, State, rejection::JsonRejection},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
};
use serde::Deserialize;
use serde_json::json;
use sqlx::FromRow;
use std::collections::HashMap;
use time::{OffsetDateTime, format_description};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct CheckIn {
    pub item_id: Option<Uuid>,
    pub item: Option<ItemRef>,
    pub session_id: Option<String>,
    pub play_session_id: Option<String>,
    pub media_source_id: Option<Uuid>,
    pub position_ticks: Option<i64>,
    pub playback_start_time_ticks: Option<i64>,
    pub run_time_ticks: Option<i64>,
    pub play_method: Option<String>,
    pub is_paused: Option<bool>,
    pub can_seek: Option<bool>,
    pub audio_stream_index: Option<i32>,
    pub subtitle_stream_index: Option<i32>,
    pub failed: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ItemRef {
    pub id: Option<Uuid>,
}

#[derive(Debug, FromRow)]
struct ItemData {
    played: bool,
    play_count: i32,
    last_played_at: Option<OffsetDateTime>,
    position_ticks: i64,
    played_percentage: Option<f64>,
}

pub fn emby_routes() -> Router<AppState> {
    Router::new()
        .route("/Sessions/Playing", post(start))
        .route("/Sessions/Playing/Progress", post(progress))
        .route("/Sessions/Playing/Ping", post(ping))
        .route("/Sessions/Playing/Stopped", post(stop))
        .route(
            "/Users/{UserId}/PlayedItems/{Id}",
            post(mark_played).delete(mark_unplayed),
        )
        .route("/Sessions/Capabilities", post(update_capabilities))
        .route(
            "/Sessions/Capabilities/Full",
            post(update_full_capabilities),
        )
        .route("/Sessions/{Id}/Command", post(remote_command))
        .route(
            "/Sessions/{Id}/Command/{Command}",
            post(remote_named_command),
        )
        .route("/Sessions/{Id}/Message", post(remote_message))
        .route("/Sessions/{Id}/Playing", post(remote_play))
        .route("/Sessions/{Id}/Playing/{Command}", post(remote_playstate))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct CapabilityQuery {
    id: Option<String>,
    playable_media_types: Option<String>,
    supported_commands: Option<String>,
    supports_media_control: Option<bool>,
    supports_sync: Option<bool>,
    supports_persistent_identifier: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RemoteCommandBody {
    name: String,
    arguments: Option<HashMap<String, String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct FullCapabilities {
    playable_media_types: Option<Vec<String>>,
    supported_commands: Option<Vec<String>>,
    supports_media_control: Option<bool>,
    supports_sync: Option<bool>,
    supports_persistent_identifier: Option<bool>,
}

async fn device_in_server(
    pool: &sqlx::PgPool,
    context: &AuthContext,
    session_id: &str,
) -> Result<Uuid, AuthError> {
    if session_id.is_empty() || session_id.len() > 256 {
        return Err(AuthError::BadRequest);
    }
    sqlx::query_scalar("SELECT d.id FROM sessions s JOIN devices d ON d.id=s.device_id AND d.server_id=s.server_id WHERE s.id::text=$1 AND s.server_id=$2 AND ($3 OR s.user_id=$4) AND s.ended_at IS NULL")
        .bind(session_id).bind(context.server_id).bind(context.is_admin).bind(context.user_id).fetch_optional(pool).await.map_err(|_|AuthError::Unavailable)?.ok_or(AuthError::Forbidden)
}

fn parse_csv(value: Option<&str>, max: usize) -> Result<Vec<String>, AuthError> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    if value.len() > 4096 || value.chars().any(char::is_control) {
        return Err(AuthError::BadRequest);
    }
    let values: Vec<String> = value
        .split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .collect();
    if values.len() > max || values.iter().any(|v| v.len() > 128) {
        return Err(AuthError::BadRequest);
    }
    Ok(values)
}

async fn update_capabilities(
    State(state): State<AppState>,
    context: AuthContext,
    Query(query): Query<CapabilityQuery>,
) -> Result<Response, AuthError> {
    let external = query.id.as_deref().ok_or(AuthError::BadRequest)?;
    let device_id: Uuid =
        sqlx::query_scalar("SELECT id FROM devices WHERE server_id=$1 AND device_id=$2")
            .bind(context.server_id)
            .bind(external)
            .fetch_optional(&state.pool)
            .await
            .map_err(|_| AuthError::Unavailable)?
            .ok_or(AuthError::Forbidden)?;
    sqlx::query("UPDATE devices SET playable_media_types=$3,supported_commands=$4,supports_media_control=$5,supports_sync=$6,capabilities=jsonb_build_object('supportsPersistentIdentifier',$7) WHERE id=$1 AND server_id=$2")
        .bind(device_id).bind(context.server_id).bind(parse_csv(query.playable_media_types.as_deref(),32)?).bind(parse_csv(query.supported_commands.as_deref(),128)?).bind(query.supports_media_control.unwrap_or(false)).bind(query.supports_sync.unwrap_or(false)).bind(query.supports_persistent_identifier.unwrap_or(false)).execute(&state.pool).await.map_err(|_|AuthError::Unavailable)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn update_full_capabilities(
    State(state): State<AppState>,
    context: AuthContext,
    Query(query): Query<HashMap<String, String>>,
    body: Result<Json<FullCapabilities>, JsonRejection>,
) -> Result<Response, AuthError> {
    let external = query
        .get("Id")
        .filter(|value| !value.is_empty() && value.len() <= 256)
        .ok_or(AuthError::BadRequest)?;
    let body = body.map_err(|_| AuthError::BadRequest)?.0;
    let device_id: Uuid =
        sqlx::query_scalar("SELECT id FROM devices WHERE server_id=$1 AND device_id=$2")
            .bind(context.server_id)
            .bind(external)
            .fetch_optional(&state.pool)
            .await
            .map_err(|_| AuthError::Unavailable)?
            .ok_or(AuthError::Forbidden)?;
    let media = body.playable_media_types.unwrap_or_default();
    let commands = body.supported_commands.unwrap_or_default();
    if media.len() > 32
        || commands.len() > 128
        || media
            .iter()
            .chain(commands.iter())
            .any(|value| value.len() > 128 || value.chars().any(char::is_control))
    {
        return Err(AuthError::BadRequest);
    }
    sqlx::query("UPDATE devices SET playable_media_types=$3,supported_commands=$4,supports_media_control=$5,supports_sync=$6,capabilities=jsonb_build_object('supportsPersistentIdentifier',$7) WHERE id=$1 AND server_id=$2").bind(device_id).bind(context.server_id).bind(media).bind(commands).bind(body.supports_media_control.unwrap_or(false)).bind(body.supports_sync.unwrap_or(false)).bind(body.supports_persistent_identifier.unwrap_or(false)).execute(&state.pool).await.map_err(|_|AuthError::Unavailable)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn remote_command(
    State(state): State<AppState>,
    context: AuthContext,
    Path(id): Path<String>,
    body: Result<Json<RemoteCommandBody>, JsonRejection>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let body = body.map_err(|_| AuthError::BadRequest)?.0;
    store_remote_command(&state.pool, &context, id, body).await
}

async fn store_remote_command(
    pool: &sqlx::PgPool,
    context: &AuthContext,
    id: String,
    body: RemoteCommandBody,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let device = device_in_server(pool, context, &id).await?;
    if body.name.is_empty() || body.name.len() > 64 || body.name.chars().any(char::is_control) {
        return Err(AuthError::BadRequest);
    }
    sqlx::query("UPDATE playback_sessions SET requested_command=$3,command_payload=$4,last_reported_at=clock_timestamp() WHERE server_id=$1 AND device_id=$2 AND state IN ('playing','paused')")
        .bind(context.server_id).bind(device).bind(&body.name).bind(serde_json::json!(body.arguments.unwrap_or_default())).execute(pool).await.map_err(|_|AuthError::Unavailable)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn remote_named_command(
    State(state): State<AppState>,
    context: AuthContext,
    Path((id, command)): Path<(String, String)>,
    body: Result<Json<RemoteCommandBody>, JsonRejection>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    let mut body = body.map_err(|_| AuthError::BadRequest)?.0;
    body.name = command;
    store_remote_command(&state.pool, &context, id, body).await
}

async fn remote_message(
    State(state): State<AppState>,
    context: AuthContext,
    Path(id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, AuthError> {
    let text = query
        .get("Text")
        .filter(|v| !v.is_empty() && v.len() <= 2048 && !v.chars().any(char::is_control))
        .ok_or(AuthError::BadRequest)?;
    store_remote_command(
        &state.pool,
        &context,
        id,
        RemoteCommandBody {
            name: "DisplayMessage".into(),
            arguments: Some(HashMap::from([
                ("Text".into(), text.clone()),
                (
                    "Header".into(),
                    query.get("Header").cloned().unwrap_or_default(),
                ),
                (
                    "TimeoutMs".into(),
                    query.get("TimeoutMs").cloned().unwrap_or_default(),
                ),
            ])),
        },
    )
    .await
}

async fn remote_play(
    State(state): State<AppState>,
    context: AuthContext,
    Path(id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, AuthError> {
    let command = query
        .get("PlayCommand")
        .map(String::as_str)
        .unwrap_or("PlayNow");
    if !matches!(
        command,
        "PlayNow" | "PlayNext" | "PlayLast" | "PlayInstantMix" | "PlayShuffle"
    ) {
        return Err(AuthError::BadRequest);
    }
    store_remote_command(
        &state.pool,
        &context,
        id,
        RemoteCommandBody {
            name: "Play".into(),
            arguments: Some(HashMap::from([("PlayCommand".into(), command.to_owned())])),
        },
    )
    .await
}

async fn remote_playstate(
    State(state): State<AppState>,
    context: AuthContext,
    Path((id, command)): Path<(String, String)>,
) -> Result<Response, AuthError> {
    context.require_admin()?;
    if !matches!(
        command.as_str(),
        "Stop"
            | "Pause"
            | "Unpause"
            | "NextTrack"
            | "PreviousTrack"
            | "Seek"
            | "Rewind"
            | "FastForward"
            | "PlayPause"
    ) {
        return Err(AuthError::BadRequest);
    }
    remote_command(
        State(state),
        context,
        Path(id),
        Ok(Json(RemoteCommandBody {
            name: command,
            arguments: None,
        })),
    )
    .await
}

async fn item_in_server(
    pool: &sqlx::PgPool,
    context: &AuthContext,
    id: Uuid,
) -> Result<bool, AuthError> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM media_items WHERE id=$1 AND server_id=$2)")
        .bind(id)
        .bind(context.server_id)
        .fetch_one(pool)
        .await
        .map_err(|_| AuthError::Unavailable)
}

fn get_item_id(body: &CheckIn) -> Result<Uuid, AuthError> {
    body.item_id
        .or_else(|| body.item.as_ref().and_then(|item| item.id))
        .ok_or(AuthError::BadRequest)
}

fn get_play_session_id(body: &CheckIn) -> Result<&str, AuthError> {
    body.play_session_id
        .as_deref()
        .filter(|value| !value.is_empty() && value.len() <= 256)
        .ok_or(AuthError::BadRequest)
}

async fn update(
    context: &AuthContext,
    pool: &sqlx::PgPool,
    body: CheckIn,
    state: &str,
) -> Result<Response, AuthError> {
    let play_session_id = get_play_session_id(&body)?;
    let item = get_item_id(&body)?;
    if body
        .media_source_id
        .is_some_and(|value| value == Uuid::nil())
    {
        return Err(AuthError::BadRequest);
    }
    let _protocol_fields = (
        body.session_id.as_deref(),
        body.playback_start_time_ticks,
        body.play_method.as_deref(),
        body.can_seek,
    );
    let ticks = body.position_ticks;
    if body
        .session_id
        .as_deref()
        .is_some_and(|value| value.is_empty() || value.len() > 256)
        || ticks.is_some_and(|value| value < 0)
        || body.run_time_ticks.is_some_and(|value| value < 0)
        || body.audio_stream_index.is_some_and(|value| value < 0)
        || body.subtitle_stream_index.is_some_and(|value| value < 0)
    {
        return Err(AuthError::BadRequest);
    }
    let position = ticks.map(|value| value / 10_000);
    let duration = body.run_time_ticks.map(|value| value / 10_000);
    let mut tx = pool.begin().await.map_err(|_| AuthError::Unavailable)?;
    let item_exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM media_items WHERE id=$1 AND server_id=$2)")
            .bind(item)
            .bind(context.server_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| AuthError::Unavailable)?;
    if !item_exists {
        return Err(AuthError::Forbidden);
    }

    // PlaySessionId is looked up in a server/user/device-scoped table. SessionId
    // is a separate Emby server-session identifier and is deliberately not used
    // as a Yunova playback_sessions primary key.
    let mapped: (Uuid, Uuid, Uuid) = sqlx::query_as(
        "SELECT a.session_id,p.item_id,p.version_id FROM playback_session_aliases a JOIN playback_sessions p ON p.id=a.session_id AND p.server_id=a.server_id AND p.user_id=a.user_id AND p.device_id=a.device_id WHERE a.server_id=$1 AND a.user_id=$2 AND a.device_id=$3 AND a.play_session_id=$4 FOR UPDATE OF a,p",
    )
    .bind(context.server_id)
    .bind(context.user_id)
    .bind(context.device_id)
    .bind(play_session_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| AuthError::Unavailable)?
    .ok_or(AuthError::Forbidden)?;
    let (session_id, aliased_item_id, aliased_version_id) = mapped;
    if aliased_item_id != item
        || body
            .media_source_id
            .is_some_and(|source_id| source_id != aliased_version_id)
    {
        return Err(AuthError::Forbidden);
    }

    let result: Option<(Uuid, i64, i64, i64)> = sqlx::query_as(
        "UPDATE playback_sessions SET position_ms=COALESCE($4,position_ms),duration_ms=COALESCE($5,duration_ms),state=$6,sequence=sequence+1,last_reported_at=clock_timestamp(),ended_at=CASE WHEN $6 IN ('stopped','ended') THEN clock_timestamp() ELSE NULL END,audio_stream_index=COALESCE($8,audio_stream_index),subtitle_stream_index=COALESCE($9,subtitle_stream_index),play_method=COALESCE($10,play_method) WHERE id=$1 AND server_id=$2 AND user_id=$3 AND item_id=$7 AND state NOT IN ('stopped','ended') RETURNING version_id,duration_ms,session_order,sequence",
    )
    .bind(session_id)
    .bind(context.server_id)
    .bind(context.user_id)
    .bind(position)
    .bind(duration)
    .bind(state)
    .bind(item)
    .bind(body.audio_stream_index)
    .bind(body.subtitle_stream_index)
    .bind(body.play_method.as_deref())
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let Some((version_id, duration_ms, session_order, sequence)) = result else {
        return Err(AuthError::Forbidden);
    };
    let saved_position: i64 =
        sqlx::query_scalar("SELECT position_ms FROM playback_sessions WHERE id=$1")
            .bind(session_id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| AuthError::Unavailable)?;
    let completed =
        state == "ended" && duration_ms > 0 && saved_position >= duration_ms.saturating_mul(9) / 10;

    let progress_updated = sqlx::query(
        "INSERT INTO playback_progress(server_id,user_id,item_id,version_id,position_ms,duration_ms,sequence,completed,session_order) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT(server_id,user_id,item_id) DO UPDATE SET version_id=EXCLUDED.version_id,position_ms=EXCLUDED.position_ms,duration_ms=EXCLUDED.duration_ms,sequence=EXCLUDED.sequence,completed=EXCLUDED.completed,session_order=EXCLUDED.session_order,updated_at=clock_timestamp() WHERE (playback_progress.session_order,playback_progress.sequence)<(EXCLUDED.session_order,EXCLUDED.sequence)",
    )
    .bind(context.server_id)
    .bind(context.user_id)
    .bind(item)
    .bind(version_id)
    .bind(saved_position)
    .bind(duration_ms)
    .bind(sequence)
    .bind(completed)
    .bind(session_order)
    .execute(&mut *tx)
    .await
    .map_err(|_| AuthError::Unavailable)?
    .rows_affected() == 1;

    if state == "stopped" || state == "ended" {
        sqlx::query("UPDATE playback_stream_grants SET revoked_at=clock_timestamp() WHERE session_id=$1 AND revoked_at IS NULL")
            .bind(session_id)
            .execute(&mut *tx)
            .await
            .map_err(|_| AuthError::Unavailable)?;
    }
    if completed && progress_updated {
        sqlx::query("INSERT INTO user_item_data(server_id,user_id,item_id,played,play_count,last_played_at) VALUES($1,$2,$3,TRUE,1,clock_timestamp()) ON CONFLICT(server_id,user_id,item_id) DO UPDATE SET played=TRUE,play_count=user_item_data.play_count+1,last_played_at=clock_timestamp()")
            .bind(context.server_id)
            .bind(context.user_id)
            .bind(item)
            .execute(&mut *tx)
            .await
            .map_err(|_| AuthError::Unavailable)?;
    }
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn start(
    State(state): State<AppState>,
    context: AuthContext,
    body: Result<Json<CheckIn>, JsonRejection>,
) -> Result<Response, AuthError> {
    update(
        &context,
        &state.pool,
        body.map_err(|_| AuthError::BadRequest)?.0,
        "playing",
    )
    .await
}

async fn progress(
    State(state): State<AppState>,
    context: AuthContext,
    body: Result<Json<CheckIn>, JsonRejection>,
) -> Result<Response, AuthError> {
    let body = body.map_err(|_| AuthError::BadRequest)?.0;
    let playback_state = if body.is_paused.unwrap_or(false) {
        "paused"
    } else {
        "playing"
    };
    update(&context, &state.pool, body, playback_state).await
}

async fn ping(
    State(state): State<AppState>,
    context: AuthContext,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, AuthError> {
    let play_session_id = query.get("PlaySessionId").map(String::as_str);
    if play_session_id.is_some_and(|value| value.is_empty() || value.len() > 256) {
        return Err(AuthError::BadRequest);
    }
    let result = sqlx::query(
        "UPDATE playback_sessions p SET last_reported_at=clock_timestamp() WHERE p.server_id=$1 AND p.user_id=$2 AND p.device_id=$3 AND p.state NOT IN ('stopped','ended') AND ($4::text IS NULL OR EXISTS (SELECT 1 FROM playback_session_aliases a WHERE a.server_id=p.server_id AND a.user_id=p.user_id AND a.device_id=p.device_id AND a.session_id=p.id AND a.play_session_id=$4))",
    )
    .bind(context.server_id)
    .bind(context.user_id)
    .bind(context.device_id)
    .bind(play_session_id)
    .execute(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    if play_session_id.is_some() && result.rows_affected() == 0 {
        return Err(AuthError::Forbidden);
    }
    Ok(StatusCode::OK.into_response())
}

async fn stop(
    State(state): State<AppState>,
    context: AuthContext,
    body: Result<Json<CheckIn>, JsonRejection>,
) -> Result<Response, AuthError> {
    let body = body.map_err(|_| AuthError::BadRequest)?.0;
    let playback_state = if body.failed.unwrap_or(false) {
        "stopped"
    } else {
        "ended"
    };
    update(&context, &state.pool, body, playback_state).await
}

fn parse_date_played(value: Option<&str>) -> Result<Option<OffsetDateTime>, AuthError> {
    let Some(value) = value else { return Ok(None) };
    let format =
        format_description::parse_borrowed::<2>("[year][month][day][hour][minute][second]")
            .map_err(|_| AuthError::Unavailable)?;
    let date = time::PrimitiveDateTime::parse(value, &format).map_err(|_| AuthError::BadRequest)?;
    Ok(Some(date.assume_utc()))
}

async fn set_played(
    state: AppState,
    context: AuthContext,
    user: Uuid,
    item: Uuid,
    date_played: Option<String>,
    played: bool,
) -> Result<Response, AuthError> {
    context.require_user(user)?;
    if !item_in_server(&state.pool, &context, item).await? {
        return Err(AuthError::Forbidden);
    }
    let played_at = if played {
        parse_date_played(date_played.as_deref())?.or_else(|| Some(OffsetDateTime::now_utc()))
    } else {
        None
    };
    let mut tx = state
        .pool
        .begin()
        .await
        .map_err(|_| AuthError::Unavailable)?;
    sqlx::query("INSERT INTO user_item_data(server_id,user_id,item_id,played,play_count,last_played_at) VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT(server_id,user_id,item_id) DO UPDATE SET played=EXCLUDED.played,play_count=CASE WHEN $4 THEN CASE WHEN user_item_data.played THEN user_item_data.play_count ELSE user_item_data.play_count+1 END ELSE 0 END,last_played_at=CASE WHEN $4 THEN COALESCE($6,user_item_data.last_played_at,clock_timestamp()) ELSE NULL END")
        .bind(context.server_id)
        .bind(user)
        .bind(item)
        .bind(played)
        .bind(i32::from(played))
        .bind(played_at)
        .execute(&mut *tx)
        .await
        .map_err(|_| AuthError::Unavailable)?;
    let data: ItemData = sqlx::query_as(
        "SELECT d.played,d.play_count,d.last_played_at,COALESCE(p.position_ms*10000,0)::BIGINT AS position_ticks,CASE WHEN COALESCE(p.duration_ms,0)>0 THEN LEAST(p.position_ms::DOUBLE PRECISION/p.duration_ms::DOUBLE PRECISION*100.0,100.0) ELSE NULL END AS played_percentage FROM user_item_data d LEFT JOIN playback_progress p ON p.server_id=d.server_id AND p.user_id=d.user_id AND p.item_id=d.item_id WHERE d.server_id=$1 AND d.user_id=$2 AND d.item_id=$3 FOR UPDATE OF d",
    )
    .bind(context.server_id)
    .bind(user)
    .bind(item)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    tx.commit().await.map_err(|_| AuthError::Unavailable)?;
    let response = json!({
        "ItemId": item,
        "Played": data.played,
        "PlayCount": data.play_count,
        "PlaybackPositionTicks": data.position_ticks,
        "LastPlayedDate": data.last_played_at.map(|value| value.format(&time::format_description::well_known::Rfc3339).unwrap_or_default()),
        "PlayedPercentage": data.played_percentage,
        "IsFavorite": false,
        "Key": item.to_string(),
    });
    Ok((StatusCode::OK, Json(response)).into_response())
}

async fn mark_played(
    State(state): State<AppState>,
    context: AuthContext,
    Path((user, item)): Path<(Uuid, Uuid)>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, AuthError> {
    set_played(
        state,
        context,
        user,
        item,
        query.get("DatePlayed").cloned(),
        true,
    )
    .await
}

async fn mark_unplayed(
    State(state): State<AppState>,
    context: AuthContext,
    Path((user, item)): Path<(Uuid, Uuid)>,
    Query(_query): Query<HashMap<String, String>>,
) -> Result<Response, AuthError> {
    set_played(state, context, user, item, None, false).await
}
