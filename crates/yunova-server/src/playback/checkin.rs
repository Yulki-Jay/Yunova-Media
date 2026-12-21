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
