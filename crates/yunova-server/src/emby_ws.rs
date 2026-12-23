//! Emby WebSocket envelope, capability report, and durable server-to-client command delivery.
use axum::{
    Router,
    extract::{
        Query, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    response::Response,
    routing::get,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use std::sync::Arc;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use uuid::Uuid;

use crate::{
    AppState,
    auth::{AuthContext, AuthError},
};

const MAX_COMMAND_BYTES: usize = 16 * 1024;
const POLL_MS: u64 = 700;
const AUTH_CHECK_SECONDS: u64 = 30;
const MAX_WEBSOCKET_CONNECTIONS: usize = 256;
static WEBSOCKET_CONNECTIONS: std::sync::LazyLock<Arc<Semaphore>> =
    std::sync::LazyLock::new(|| Arc::new(Semaphore::new(MAX_WEBSOCKET_CONNECTIONS)));

#[derive(Debug, Deserialize)]
struct WebSocketQuery {
    #[serde(rename = "deviceId", alias = "device_id")]
    device_id: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
struct Envelope {
    #[serde(rename = "MessageType")]
    message_type: String,
    #[serde(rename = "Data")]
    data: Option<Value>,
}

#[derive(Debug, FromRow)]
struct PendingCommand {
    id: Uuid,
    message_type: String,
    data: Value,
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/embywebsocket", get(upgrade))
}

pub struct UserDataChangedEvent {
    user_id: Uuid,
    data: Value,
    delivery_targets: Vec<(Uuid, Uuid)>,
}

/// Build a complete Emby UserDataChanged payload from the caller's transaction snapshot.
pub async fn user_data_changed_event(
    connection: &mut sqlx::PgConnection,
    server_id: Uuid,
    user_id: Uuid,
    item_id: Uuid,
) -> Result<Option<UserDataChangedEvent>, sqlx::Error> {
    let data: Option<Value> = sqlx::query_scalar(
        r#"SELECT jsonb_build_object(
               'UserId', $2,
               'UserDataList', jsonb_build_array(jsonb_build_object(
                   'ItemId', i.id,
                   'IsFavorite', EXISTS (
                       SELECT 1 FROM user_favorites f
                       WHERE f.server_id=i.server_id AND f.user_id=$2 AND f.item_id=i.id
                   ),
                   'Played', COALESCE(d.played,FALSE),
                   'PlayCount', COALESCE(d.play_count,0),
                   'LastPlayedDate', d.last_played_at,
                   'PlaybackPositionTicks', COALESCE(p.position_ms,0)::NUMERIC*10000,
                   'PlayedPercentage', CASE WHEN COALESCE(p.duration_ms,0)>0
                       THEN LEAST(p.position_ms::DOUBLE PRECISION/p.duration_ms::DOUBLE PRECISION*100.0,100.0)
                       ELSE NULL END
               )))
           FROM media_items i
           LEFT JOIN user_item_data d ON d.server_id=i.server_id AND d.user_id=$2 AND d.item_id=i.id
           LEFT JOIN playback_progress p ON p.server_id=i.server_id AND p.user_id=$2 AND p.item_id=i.id
           WHERE i.server_id=$1 AND i.id=$3"#,
    )
    .bind(server_id)
    .bind(user_id)
    .bind(item_id)
    .fetch_optional(&mut *connection)
    .await?;
    let Some(data) = data else {
        return Ok(None);
    };
    let delivery_targets: Vec<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT s.id,s.device_id FROM sessions s JOIN user_tokens t ON t.id=s.token_id AND t.server_id=s.server_id JOIN users u ON u.id=s.user_id AND u.server_id=s.server_id WHERE s.server_id=$1 AND s.user_id=$2 AND s.ended_at IS NULL AND t.revoked_at IS NULL AND t.expires_at>CURRENT_TIMESTAMP AND NOT u.is_disabled ORDER BY s.id",
    )
    .bind(server_id)
    .bind(user_id)
    .fetch_all(&mut *connection)
    .await?;
    Ok(Some(UserDataChangedEvent {
        user_id,
        data,
        delivery_targets,
    }))
}

/// Queue the event for authenticated active sessions, keeping queue pressure bounded.
pub async fn enqueue_user_data_changed(
    connection: &mut sqlx::PgConnection,
    server_id: Uuid,
    event: UserDataChangedEvent,
) -> Result<(), sqlx::Error> {
    for (session_id, device_id) in event.delivery_targets {
        let locked: bool = sqlx::query_scalar("SELECT pg_try_advisory_xact_lock($1,$2)")
            .bind(session_id.as_u128() as i32)
            .bind((session_id.as_u128() >> 96) as i32)
            .fetch_one(&mut *connection)
            .await?;
        if !locked {
            continue;
        }
        sqlx::query(
            "UPDATE emby_remote_commands SET status='expired',delivery_owner=NULL,lease_until=NULL WHERE id IN (SELECT id FROM emby_remote_commands WHERE session_id=$1 AND status IN ('queued','delivering') AND expires_at<=clock_timestamp() ORDER BY expires_at,id LIMIT 32 FOR UPDATE SKIP LOCKED)",
        )
        .bind(session_id)
        .execute(&mut *connection)
        .await?;
        let pending: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM emby_remote_commands WHERE session_id=$1 AND status IN ('queued','delivering') AND expires_at>clock_timestamp()",
        )
        .bind(session_id)
        .fetch_one(&mut *connection)
        .await?;
        if pending >= 64 {
            let _ = sqlx::query(
                "DELETE FROM emby_remote_commands WHERE id IN (SELECT id FROM emby_remote_commands WHERE session_id=$1 AND status IN ('sent','expired') AND COALESCE(delivered_at,expires_at)<clock_timestamp()-INTERVAL '1 day' ORDER BY COALESCE(delivered_at,expires_at),id LIMIT 32 FOR UPDATE SKIP LOCKED)",
            )
            .bind(session_id)
            .execute(&mut *connection)
            .await?;
        }
        let pending_after_cleanup: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM emby_remote_commands WHERE session_id=$1 AND status IN ('queued','delivering') AND expires_at>clock_timestamp()",
        )
        .bind(session_id)
        .fetch_one(&mut *connection)
        .await?;
        if pending_after_cleanup >= 64 {
            continue;
        }
        sqlx::query(
            "INSERT INTO emby_remote_commands(id,server_id,user_id,session_id,device_id,message_type,data) SELECT gen_random_uuid(),s.server_id,s.user_id,s.id,s.device_id,'UserDataChanged',$5 FROM sessions s JOIN user_tokens t ON t.id=s.token_id AND t.server_id=s.server_id JOIN users u ON u.id=s.user_id AND u.server_id=s.server_id WHERE s.id=$2 AND s.server_id=$1 AND s.user_id=$3 AND s.device_id=$4 AND s.ended_at IS NULL AND t.revoked_at IS NULL AND t.expires_at>CURRENT_TIMESTAMP AND NOT u.is_disabled",
        )
        .bind(server_id)
        .bind(session_id)
        .bind(event.user_id)
        .bind(device_id)
        .bind(&event.data)
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

async fn upgrade(
    State(state): State<AppState>,
    context: AuthContext,
    Query(query): Query<WebSocketQuery>,
    websocket: WebSocketUpgrade,
) -> Result<Response, AuthError> {
    if query.device_id.is_empty()
        || query.device_id.len() > 256
        || query.device_id.chars().any(char::is_control)
    {
        return Err(AuthError::BadRequest);
    }
    let identity: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT s.id,d.device_id FROM sessions s JOIN devices d ON d.id=s.device_id AND d.server_id=s.server_id WHERE s.server_id=$1 AND s.user_id=$2 AND s.token_id=$3 AND s.device_id=$4 AND s.ended_at IS NULL",
    )
    .bind(context.server_id)
    .bind(context.user_id)
    .bind(context.token_id)
    .bind(context.device_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(|_| AuthError::Unavailable)?;
    let Some((session_id, device_id)) = identity else {
        return Err(AuthError::Unauthorized);
    };
    if query.device_id != device_id {
        return Err(AuthError::Unauthorized);
    }
    let permit = Arc::clone(&WEBSOCKET_CONNECTIONS)
        .try_acquire_owned()
        .map_err(|_| AuthError::RateLimited)?;
    let pool = state.pool.clone();
    Ok(websocket
        .max_message_size(MAX_COMMAND_BYTES)
        .max_frame_size(MAX_COMMAND_BYTES)
        .on_upgrade(move |socket| {
            run_session(socket, pool, context, session_id, device_id, permit)
        }))
}

async fn run_session(
    mut socket: WebSocket,
    pool: sqlx::PgPool,
    context: AuthContext,
    session_id: Uuid,
    device_id: String,
    _permit: OwnedSemaphorePermit,
) {
    let owner = Uuid::new_v4();
    let mut poll = tokio::time::interval(std::time::Duration::from_millis(POLL_MS));
    let mut auth_check = tokio::time::interval_at(
        tokio::time::Instant::now() + std::time::Duration::from_secs(AUTH_CHECK_SECONDS),
        std::time::Duration::from_secs(AUTH_CHECK_SECONDS),
    );
    poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    auth_check.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            message = socket.recv() => match message {
                Some(Ok(Message::Text(text))) => {
                    if text.len() > MAX_COMMAND_BYTES
                        || handle_client_message(&pool, &context, &device_id, &text).await.is_err()
                    {
                        let _ = socket.send(Message::Close(None)).await;
                        break;
                    }
                }
                Some(Ok(Message::Close(_))) | None => break,
                Some(Ok(Message::Ping(payload))) => {
                    let _ = socket.send(Message::Pong(payload)).await;
                }
                Some(Ok(Message::Pong(_))) => {},
                Some(Ok(Message::Binary(_))) | Some(Err(_)) => break,
            },
            _ = poll.tick() => {
                if tokio::time::timeout(
                    std::time::Duration::from_secs(5),
                    session_is_authorized(&pool, &context, session_id),
                ).await.map_or(true, |result| result.map_or(true, |authorized| !authorized)) {
                    let _ = socket.send(Message::Close(None)).await;
                    break;
                }
                let commands = match claim_pending_commands(&pool, &context, session_id, owner).await {
                    Ok(commands) => commands,
                    Err(_) => {
                        let _ = socket.send(Message::Close(None)).await;
                        break;
                    }
                };
                let mut failed = false;
                for command in commands {
                    let envelope = Envelope {
                        message_type: command.message_type,
                        data: Some(command.data),
                    };
                    let Ok(value) = serde_json::to_string(&envelope) else {
                        failed = true;
                        break;
                    };
                    if tokio::time::timeout(
                        std::time::Duration::from_secs(5),
                        socket.send(Message::Text(value.into())),
                    ).await.map_or(true, |result| result.is_err()) {
                        failed = true;
                        break;
                    }
                    if mark_delivered(&pool, command.id, owner).await.is_err() {
                        failed = true;
                        break;
                    }
                }
                if failed {
                    break;
                }
            },
            _ = auth_check.tick() => {
                if tokio::time::timeout(
                    std::time::Duration::from_secs(5),
                    session_is_authorized(&pool, &context, session_id),
                ).await.map_or(true, |result| result.map_or(true, |authorized| !authorized)) {
                    let _ = socket.send(Message::Close(None)).await;
                    break;
                }
            },
        }
    }
    release_unfinished(&pool, owner).await;
}

async fn handle_client_message(
    pool: &sqlx::PgPool,
    context: &AuthContext,
    device_id: &str,
    text: &str,
) -> Result<(), AuthError> {
    let envelope: Envelope = serde_json::from_str(text).map_err(|_| AuthError::BadRequest)?;
    if envelope.message_type.is_empty()
        || envelope.message_type.len() > 64
        || envelope.message_type.chars().any(char::is_control)
    {
        return Err(AuthError::BadRequest);
    }
    let data = envelope.data.unwrap_or(Value::Null);
    if !data.is_object() && envelope.message_type == "Capabilities" {
        return Err(AuthError::BadRequest);
    }
    match envelope.message_type.as_str() {
        "Capabilities" => {
            if data.as_object().is_some_and(|object| object.len() > 64) {
                return Err(AuthError::BadRequest);
            }
            let playable = string_array(&data, "PlayableMediaTypes", 32)?;
            let commands = string_array(&data, "SupportedCommands", 128)?;
            let supports_media_control =
                optional_bool(&data, "SupportsMediaControl")?.unwrap_or(false);
            let supports_sync = optional_bool(&data, "SupportsSync")?.unwrap_or(false);
            let updated = sqlx::query("UPDATE devices SET playable_media_types=$3,supported_commands=$4,supports_media_control=$5,supports_sync=$6,capabilities=$7 WHERE server_id=$1 AND device_id=$2")
                .bind(context.server_id)
                .bind(device_id)
                .bind(playable)
                .bind(commands)
                .bind(supports_media_control)
                .bind(supports_sync)
                .bind(data)
                .execute(pool)
                .await
                .map_err(|_| AuthError::Unavailable)?;
            if updated.rows_affected() != 1 {
                return Err(AuthError::Unauthorized);
            }
            Ok(())
        }
        // KeepAlive is commonly sent by clients; the public WebSocket page does not define
        // client-originated messages, so unknown types are ignored instead of inventing replies.
        "KeepAlive" => Ok(()),
        _ => Ok(()),
    }
}

fn string_array(data: &Value, key: &str, max_items: usize) -> Result<Vec<String>, AuthError> {
    let Some(value) = data.get(key) else {
        return Ok(Vec::new());
    };
    let values = value.as_array().ok_or(AuthError::BadRequest)?;
    if values.len() > max_items {
        return Err(AuthError::BadRequest);
    }
    values
        .iter()
        .map(|value| {
            let value = value.as_str().ok_or(AuthError::BadRequest)?;
            if value.is_empty() || value.len() > 128 || value.chars().any(char::is_control) {
                return Err(AuthError::BadRequest);
            }
            Ok(value.to_owned())
        })
        .collect()
}

fn optional_bool(data: &Value, key: &str) -> Result<Option<bool>, AuthError> {
    data.get(key)
        .map(|value| value.as_bool().ok_or(AuthError::BadRequest))
        .transpose()
}

async fn session_is_authorized(
    pool: &sqlx::PgPool,
    context: &AuthContext,
    session_id: Uuid,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM sessions s JOIN user_tokens t ON t.id=s.token_id AND t.server_id=s.server_id JOIN users u ON u.id=s.user_id AND u.server_id=s.server_id WHERE s.id=$1 AND s.server_id=$2 AND s.user_id=$3 AND s.device_id=$4 AND s.token_id=$5 AND s.ended_at IS NULL AND t.revoked_at IS NULL AND t.expires_at>CURRENT_TIMESTAMP AND NOT u.is_disabled)",
    )
    .bind(session_id)
    .bind(context.server_id)
    .bind(context.user_id)
    .bind(context.device_id)
    .bind(context.token_id)
    .fetch_one(pool)
    .await
}

async fn claim_pending_commands(
    pool: &sqlx::PgPool,
    context: &AuthContext,
    session_id: Uuid,
    owner: Uuid,
) -> Result<Vec<PendingCommand>, sqlx::Error> {
    let mut transaction = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock($1,$2)")
        .bind(session_id.as_u128() as i32)
        .bind((session_id.as_u128() >> 96) as i32)
        .execute(&mut *transaction)
        .await?;
    sqlx::query(
        "UPDATE emby_remote_commands SET status='expired',delivery_owner=NULL,lease_until=NULL WHERE id IN (SELECT id FROM emby_remote_commands WHERE session_id=$1 AND status IN ('queued','delivering') AND expires_at<=clock_timestamp() ORDER BY expires_at,id LIMIT 32 FOR UPDATE SKIP LOCKED)",
    )
    .bind(session_id)
    .execute(&mut *transaction)
    .await?;
    let commands = sqlx::query_as(
        r#"WITH candidates AS (
               SELECT id FROM emby_remote_commands
               WHERE session_id=$1 AND expires_at>clock_timestamp()
                 AND (status='queued' OR (status='delivering' AND lease_until<=clock_timestamp()))
                 AND NOT EXISTS (
                     SELECT 1 FROM emby_remote_commands inflight
                     WHERE inflight.session_id=$1 AND inflight.status='delivering'
                       AND inflight.lease_until>clock_timestamp()
                 )
                 AND EXISTS (
                     SELECT 1 FROM sessions s
                     JOIN user_tokens t ON t.id=s.token_id AND t.server_id=s.server_id
                     JOIN users u ON u.id=s.user_id AND u.server_id=s.server_id
                     WHERE s.id=$1 AND s.server_id=$3 AND s.user_id=$4 AND s.device_id=$5
                       AND s.token_id=$6 AND s.ended_at IS NULL
                       AND t.revoked_at IS NULL AND t.expires_at>CURRENT_TIMESTAMP AND NOT u.is_disabled
                 )
               ORDER BY created_at,id
               LIMIT 1
               FOR UPDATE SKIP LOCKED
           )
           UPDATE emby_remote_commands c
           SET status='delivering',delivery_owner=$2,lease_until=clock_timestamp()+INTERVAL '30 seconds'
           FROM candidates
           WHERE c.id=candidates.id
           RETURNING c.id,c.message_type,c.data"#,
    )
    .bind(session_id)
    .bind(owner)
    .bind(context.server_id)
    .bind(context.user_id)
    .bind(context.device_id)
    .bind(context.token_id)
    .fetch_all(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(commands)
}

async fn mark_delivered(
    pool: &sqlx::PgPool,
    command_id: Uuid,
    owner: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE emby_remote_commands SET status='sent',delivered_at=clock_timestamp(),delivery_owner=NULL,lease_until=NULL WHERE id=$1 AND status='delivering' AND delivery_owner=$2")
        .bind(command_id)
        .bind(owner)
        .execute(pool)
        .await?;
    Ok(())
}

async fn release_unfinished(pool: &sqlx::PgPool, owner: Uuid) {
    let _ = sqlx::query("UPDATE emby_remote_commands SET status='queued',delivery_owner=NULL,lease_until=NULL WHERE status='delivering' AND delivery_owner=$1")
        .bind(owner)
        .execute(pool)
        .await;
}
