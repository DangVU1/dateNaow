//! `GET /api/v1/date-plans/{id}/ws`: live "reload" signals for one date
//! plan (P42, DECISIONS #35).
//!
//! Protocol:
//! 1. Before the upgrade, `Origin` must equal the origin of `APP_BASE_URL`
//!    (missing or different: 403), so another web page cannot open the
//!    socket in the user's name.
//! 2. The client's first message, within `WS_AUTH_TIMEOUT_SECS`, is
//!    `{"type":"auth","token":"<access token>"}`. The server says nothing
//!    before that. Close codes: `4408` no message in time, `4401` bad or
//!    missing token, `4404` plan not found, not visible to the user, past or
//!    cancelled (one code for all, so a hidden plan looks like a missing
//!    one), `1008` any other client message.
//! 3. Then the server sends `{"type":"ready"}`, `{"type":"changed"}` (reload
//!    the plan over REST) and finally `{"type":"cancelled"}` followed by a
//!    close with `4410`. Messages carry only `type`: every piece of data
//!    goes through REST, where permissions are checked. A ping every 30
//!    seconds keeps idle connections open.
//!
//! After `ready` the client may send nothing but control frames (ping,
//! pong, close); anything else closes the socket with `1008`. Messages and
//! frames over 4 KiB break the connection. Neither message contents nor
//! the token are ever logged.
//!
//! Protocol only: who may watch which plan is decided by the
//! `watch_plan` use case.

use std::time::Duration;

use axum::body::Bytes;
use axum::extract::rejection::PathRejection;
use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::ws::{CloseFrame, Message, Utf8Bytes, WebSocket, WebSocketUpgrade, close_code};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, header};
use axum::response::Response;
use serde::Deserialize;
use tokio::time::{Instant, MissedTickBehavior};
use tracing::Instrument;
use uuid::Uuid;

use crate::modules::auth::presentation::extractors::actor_from_token;
use crate::modules::date_plans::application::DatePlansError;
use crate::modules::date_plans::application::watch_plan::WatchPlanQuery;
use crate::modules::date_plans::infrastructure::PlanEvent;
use crate::modules::date_plans::presentation::handlers::plan_id;
use crate::shared::error::{ApiError, ErrorResponse, display_chain};
use crate::state::AppState;

/// Largest client message and frame (P42); axum's default is 64 MiB.
pub const MAX_MESSAGE_BYTES: usize = 4096;
/// How often the server pings an open socket (P42).
const PING_PERIOD: Duration = Duration::from_secs(30);
/// How long a closing socket waits for the client's close reply.
const CLOSE_GRACE: Duration = Duration::from_secs(1);

/// No `auth` message in time.
pub const CLOSE_AUTH_TIMEOUT: u16 = 4408;
/// Bad, expired or missing token.
pub const CLOSE_BAD_TOKEN: u16 = 4401;
/// No such plan, not visible to the user, past or cancelled.
pub const CLOSE_NOT_FOUND: u16 = 4404;
/// Sent after `cancelled`.
pub const CLOSE_CANCELLED: u16 = 4410;

const READY: &str = r#"{"type":"ready"}"#;
const CHANGED: &str = r#"{"type":"changed"}"#;
const CANCELLED: &str = r#"{"type":"cancelled"}"#;

#[utoipa::path(
    get,
    path = "/api/v1/date-plans/{id}/ws",
    tag = "date-plans",
    params(("id" = String, Path, description = "Plan id (UUID)")),
    description = "WebSocket of live reload signals for one date plan (P42); OpenAPI cannot describe the messages, so they are listed here.\n\n\
        The `Origin` header must equal the origin of `APP_BASE_URL`, else 403 before the upgrade. Messages and frames are capped at 4 KiB.\n\n\
        Client → server: only the first message, `{\"type\":\"auth\",\"token\":\"<access token>\"}`, within `WS_AUTH_TIMEOUT_SECS` (default 5 s). Nothing is sent before it.\n\n\
        Server → client: `{\"type\":\"ready\"}` after a successful auth, `{\"type\":\"changed\"}` when something both people see changed (reload `GET /api/v1/date-plans/{id}`), `{\"type\":\"cancelled\"}` when the plan is cancelled (also by unlinking). Messages carry only `type`. A ping every 30 s.\n\n\
        Close codes: `4408` no auth message in time; `4401` bad, expired or missing token; `4404` no such plan, not visible to the user, past or cancelled; `4410` after `cancelled`; `1008` any client message other than the first `auth` (control frames aside); `1011` server error.",
    responses(
        (status = 101, description = "Switching to the WebSocket protocol"),
        (status = 400, description = "`websocket_required`: not a WebSocket upgrade request", body = ErrorResponse),
        (status = 403, description = "`forbidden`: `Origin` missing or not the app's origin", body = ErrorResponse),
    )
)]
pub async fn plan_socket(
    State(state): State<AppState>,
    headers: HeaderMap,
    path: Result<Path<String>, PathRejection>,
    upgrade: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Result<Response, ApiError> {
    if !origin_allowed(&headers, state.config.app_origin().as_deref()) {
        return Err(ApiError::Forbidden);
    }
    let upgrade = upgrade.map_err(|_| ApiError::BadRequest("websocket_required"))?;
    // Not a UUID: the nil id, which matches no plan (answered with 4404
    // after the auth, like any unknown id).
    let plan_id = plan_id(path);
    // axum runs the upgraded socket in its own task; carry the request's
    // span (and its request id) along so socket logs join the request log.
    let span = tracing::Span::current();
    Ok(upgrade
        .max_message_size(MAX_MESSAGE_BYTES)
        .max_frame_size(MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| serve(socket, state, plan_id).instrument(span)))
}

/// `Origin` is present and equals `expected`, the app's origin (`None`,
/// for an unusable `APP_BASE_URL`, allows nothing). Browsers send the
/// origin in the same form as `Config::app_origin` (RFC 6454).
fn origin_allowed(headers: &HeaderMap, expected: Option<&str>) -> bool {
    let Some(expected) = expected else {
        return false;
    };
    headers
        .get(header::ORIGIN)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|origin| origin.eq_ignore_ascii_case(expected))
}

/// How a socket ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// The server closes it with this code.
    Close(u16),
    /// The client sent a close frame: tungstenite has queued the reply,
    /// which the next read sends.
    PeerClosed,
    /// The connection broke: nothing more to send.
    Gone,
}

async fn serve(mut socket: WebSocket, state: AppState, plan_id: Uuid) {
    let end = watch(&mut socket, &state, plan_id).await;
    match end {
        End::Close(code) => close(&mut socket, code).await,
        End::PeerClosed => {
            let _ = tokio::time::timeout(CLOSE_GRACE, socket.recv()).await;
        }
        End::Gone => {}
    }
    let code = match end {
        End::Close(code) => Some(code),
        End::PeerClosed | End::Gone => None,
    };
    tracing::debug!(close_code = ?code, "date plan socket ended");
}

/// Runs the protocol until the socket must end. The plan's subscription is
/// dropped on return, which removes the hub channel if it was the last
/// listener.
async fn watch(socket: &mut WebSocket, state: &AppState, plan_id: Uuid) -> End {
    let token = match auth_message(socket, state.config.ws_auth_timeout).await {
        Ok(token) => token,
        Err(end) => return end,
    };
    let Some(actor) = token.and_then(|token| actor_from_token(state, &token)) else {
        return End::Close(CLOSE_BAD_TOKEN);
    };

    // Subscribe before the check, so a change or cancel committed right
    // after it is still delivered (queued until the loop below reads it).
    let mut events = state.date_plan_hub.subscribe(plan_id);
    match state
        .date_plans
        .watch
        .execute(WatchPlanQuery { actor, plan_id })
        .await
    {
        Ok(()) => {}
        Err(DatePlansError::NotFound | DatePlansError::PlanClosed) => {
            return End::Close(CLOSE_NOT_FOUND);
        }
        Err(error) => {
            tracing::error!(error = %display_chain(&error), "date plan socket check failed");
            return End::Close(close_code::ERROR);
        }
    }
    if send_text(socket, READY).await.is_err() {
        return End::Gone;
    }

    let mut ping = tokio::time::interval_at(Instant::now() + PING_PERIOD, PING_PERIOD);
    ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        // Every send is in a branch body, never in a `select!` future, so a
        // half-sent message is never dropped by another branch winning.
        tokio::select! {
            incoming = socket.recv() => match incoming {
                // tungstenite answers pings itself.
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(Message::Close(_))) => return End::PeerClosed,
                None => return End::Gone,
                // Unexpected message, or a broken one (e.g. over 4 KiB).
                Some(Ok(Message::Text(_) | Message::Binary(_))) | Some(Err(_)) => {
                    return End::Close(close_code::POLICY);
                }
            },
            event = events.next() => match event {
                Some(PlanEvent::Changed) => {
                    if send_text(socket, CHANGED).await.is_err() {
                        return End::Gone;
                    }
                }
                Some(PlanEvent::Cancelled) => {
                    if send_text(socket, CANCELLED).await.is_err() {
                        return End::Gone;
                    }
                    return End::Close(CLOSE_CANCELLED);
                }
                // Cannot happen while subscribed; leave cleanly anyway.
                None => return End::Close(close_code::AWAY),
            },
            _ = ping.tick() => {
                if socket.send(Message::Ping(Bytes::new())).await.is_err() {
                    return End::Gone;
                }
            }
        }
    }
}

/// The client's first message, read until `wait` has passed: the token of
/// an `auth` message (`None` when it has none), or how the socket ends.
/// Control frames before it are skipped.
async fn auth_message(socket: &mut WebSocket, wait: Duration) -> Result<Option<String>, End> {
    let deadline = Instant::now() + wait;
    loop {
        let message = match tokio::time::timeout_at(deadline, socket.recv()).await {
            Err(_) => return Err(End::Close(CLOSE_AUTH_TIMEOUT)),
            Ok(None) => return Err(End::Gone),
            Ok(Some(Err(_))) => return Err(End::Close(close_code::POLICY)),
            Ok(Some(Ok(message))) => message,
        };
        match message {
            Message::Ping(_) | Message::Pong(_) => {}
            Message::Close(_) => return Err(End::PeerClosed),
            Message::Binary(_) => return Err(End::Close(close_code::POLICY)),
            Message::Text(text) => return parse_auth(text.as_str()),
        }
    }
}

/// The only message a client may send. No `Debug`: it holds the token.
#[derive(Deserialize)]
struct ClientMessage {
    #[serde(rename = "type")]
    kind: String,
    token: Option<String>,
}

/// `Ok(token)` for an `auth` message; `1008` for anything else (not a JSON
/// object, another type).
fn parse_auth(text: &str) -> Result<Option<String>, End> {
    // An object only: serde would also read a struct from a JSON array.
    let message = serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .filter(serde_json::Value::is_object)
        .and_then(|value| serde_json::from_value::<ClientMessage>(value).ok());
    match message {
        Some(message) if message.kind == "auth" => Ok(message.token),
        _ => Err(End::Close(close_code::POLICY)),
    }
}

async fn send_text(socket: &mut WebSocket, text: &'static str) -> Result<(), axum::Error> {
    socket
        .send(Message::Text(Utf8Bytes::from_static(text)))
        .await
}

/// Sends a close frame with `code` and waits briefly for the client's
/// reply, so the connection ends cleanly. Errors are ignored: the client
/// may already be gone.
async fn close(socket: &mut WebSocket, code: u16) {
    let frame = CloseFrame {
        code,
        reason: Utf8Bytes::from_static(""),
    };
    if socket.send(Message::Close(Some(frame))).await.is_err() {
        return;
    }
    let _ = tokio::time::timeout(CLOSE_GRACE, async {
        while let Some(Ok(_)) = socket.recv().await {}
    })
    .await;
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    fn headers(origin: Option<&str>) -> HeaderMap {
        let mut headers = HeaderMap::new();
        if let Some(origin) = origin {
            headers.insert(
                header::ORIGIN,
                HeaderValue::from_str(origin).expect("valid header value"),
            );
        }
        headers
    }

    const APP: Option<&str> = Some("http://localhost:5173");

    #[test]
    fn only_the_app_origin_is_allowed() {
        assert!(origin_allowed(&headers(Some("http://localhost:5173")), APP));
        assert!(origin_allowed(&headers(Some("HTTP://LOCALHOST:5173")), APP));
        for origin in [
            None,
            Some("null"),
            Some(""),
            Some("http://localhost:5174"),
            Some("https://localhost:5173"),
            Some("http://localhost"),
            Some("http://evil.example"),
            Some("http://localhost:5173.evil.example"),
            Some("http://localhost:5173/"),
        ] {
            assert!(!origin_allowed(&headers(origin), APP), "{origin:?}");
        }
    }

    #[test]
    fn an_unusable_app_base_url_allows_nothing() {
        assert!(!origin_allowed(
            &headers(Some("http://localhost:5173")),
            None
        ));
        assert!(!origin_allowed(&headers(None), None));
    }

    #[test]
    fn reads_only_auth_messages() {
        assert_eq!(
            parse_auth(r#"{"type":"auth","token":"abc"}"#),
            Ok(Some("abc".to_owned()))
        );
        assert_eq!(parse_auth(r#"{"type":"auth"}"#), Ok(None));
        for text in [
            "",
            "auth",
            "{}",
            r#"{"type":"ping"}"#,
            r#"{"type":"AUTH","token":"abc"}"#,
            r#"{"type":"auth","token":42}"#,
            r#"["auth","abc"]"#,
        ] {
            assert_eq!(
                parse_auth(text),
                Err(End::Close(close_code::POLICY)),
                "{text}"
            );
        }
    }
}
