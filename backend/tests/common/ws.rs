//! A WebSocket test client for the date plan socket (plan 3 Task 9).
//!
//! The app runs on a real TCP port (`spawn_server`), because a WebSocket
//! needs a real connection upgrade. The client is tungstenite's synchronous
//! `WebSocket` over a non-blocking adapter of a tokio `TcpStream`: every
//! read or write that would block returns `WouldBlock`, and the client
//! awaits socket readiness before retrying. This drives the protocol from
//! async tests without the `futures` crates (no extra dependency; P45).
//!
//! Every wait is bounded, so a broken server fails a test instead of
//! hanging it.

use std::io::{self, Read, Write};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::http::StatusCode;
use serde_json::Value;
use tokio::net::{TcpListener, TcpStream};
use tokio::time::Instant;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::handshake::HandshakeError;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::http::header::ORIGIN;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, WebSocket};
use tokio_tungstenite::tungstenite::{self, Message, Utf8Bytes};

use datenaow::{AppState, build_router};

/// The origin of `test_config().app_base_url`, as a browser would send it.
pub const TEST_ORIGIN: &str = "http://localhost:5173";
/// Longest wait for something that must happen.
pub const WAIT: Duration = Duration::from_secs(5);
/// How long "nothing arrives" is watched for (plan 3 Task 9: 300 ms).
pub const SILENCE: Duration = Duration::from_millis(300);

/// Serves the real router on `127.0.0.1:<random port>`, with real
/// `ConnectInfo` (the client-IP extractor needs it), until the test's
/// runtime ends. Share `state` with a `TestApp` to drive REST calls on the
/// same hub.
pub async fn spawn_server(state: AppState) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind a test port");
    let addr = listener.local_addr().expect("local address");
    let app = build_router(state).into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move {
        // Ends with the runtime; an error here would surface as failed
        // connections in the test.
        let _ = axum::serve(listener, app).await;
    });
    addr
}

/// The path of a plan's socket.
pub fn plan_socket_path(plan_id: &str) -> String {
    format!("/api/v1/date-plans/{plan_id}/ws")
}

/// Opens a WebSocket to `path`, sending `Origin: origin` when given. `Err`
/// carries the HTTP status of a refused upgrade.
pub async fn connect(
    addr: SocketAddr,
    path: &str,
    origin: Option<&str>,
) -> Result<WsClient, StatusCode> {
    let mut request = format!("ws://{addr}{path}")
        .into_client_request()
        .expect("valid WebSocket request");
    if let Some(origin) = origin {
        request.headers_mut().insert(
            ORIGIN,
            HeaderValue::from_str(origin).expect("valid Origin value"),
        );
    }
    let tcp = Arc::new(TcpStream::connect(addr).await.expect("connect"));
    let deadline = Instant::now() + WAIT;
    let mut attempt = tungstenite::client(request, NonBlocking(tcp.clone()));
    loop {
        match attempt {
            Ok((ws, _response)) => return Ok(WsClient { ws, tcp }),
            Err(HandshakeError::Failure(tungstenite::Error::Http(response))) => {
                return Err(
                    StatusCode::from_u16(response.status().as_u16()).expect("valid HTTP status")
                );
            }
            Err(HandshakeError::Failure(error)) => panic!("WebSocket handshake failed: {error}"),
            Err(HandshakeError::Interrupted(mid)) => {
                // The request is a few hundred bytes, so only the read of
                // the response can block.
                tokio::time::timeout_at(deadline, tcp.readable())
                    .await
                    .expect("handshake response in time")
                    .expect("socket readable");
                attempt = mid.handshake();
            }
        }
    }
}

/// Connects with the app's origin, authenticates with `token` and waits for
/// `ready`.
pub async fn open(addr: SocketAddr, plan_id: &str, token: &str) -> WsClient {
    let mut ws = connect(addr, &plan_socket_path(plan_id), Some(TEST_ORIGIN))
        .await
        .expect("upgrade accepted");
    ws.auth(token).await;
    let ready = ws.next_json(WAIT).await;
    assert_eq!(ready, serde_json::json!({ "type": "ready" }));
    ws
}

/// `std::io` over a tokio `TcpStream` that never blocks: an operation that
/// would block returns `WouldBlock` (what tungstenite expects of a
/// non-blocking stream).
struct NonBlocking(Arc<TcpStream>);

impl Read for NonBlocking {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.try_read(buf)
    }
}

impl Write for NonBlocking {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.try_write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn would_block(error: &tungstenite::Error) -> bool {
    matches!(error, tungstenite::Error::Io(e) if e.kind() == io::ErrorKind::WouldBlock)
}

/// How a socket was seen to end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// The server sent a close frame with this code.
    Code(u16),
    /// A close frame without a code.
    NoCode,
    /// The connection ended without a close frame.
    Dropped,
}

/// One client connection.
pub struct WsClient {
    ws: WebSocket<NonBlocking>,
    tcp: Arc<TcpStream>,
}

impl WsClient {
    /// Sends `message`, waiting while the socket's send buffer is full.
    pub async fn send(&mut self, message: Message) {
        let deadline = Instant::now() + WAIT;
        let mut result = self.ws.send(message);
        loop {
            match result {
                Ok(()) => return,
                Err(ref error) if would_block(error) => {
                    tokio::time::timeout_at(deadline, self.tcp.writable())
                        .await
                        .expect("socket writable in time")
                        .expect("socket writable");
                    result = self.ws.flush();
                }
                Err(error) => panic!("send failed: {error}"),
            }
        }
    }

    /// Sends a text message.
    pub async fn send_text(&mut self, text: &str) {
        self.send(Message::text(text)).await;
    }

    /// Starts a normal close (code 1000), as a browser leaving the page.
    pub async fn close_normally(&mut self) {
        let frame = CloseFrame {
            code: CloseCode::Normal,
            reason: Utf8Bytes::from_static(""),
        };
        self.send(Message::Close(Some(frame))).await;
    }

    /// Sends the `auth` message with `token`.
    pub async fn auth(&mut self, token: &str) {
        let message = serde_json::json!({ "type": "auth", "token": token });
        self.send_text(&message.to_string()).await;
    }

    /// The next message within `wait`, skipping nothing. `None` on timeout.
    async fn recv(&mut self, wait: Duration) -> Option<Result<Message, tungstenite::Error>> {
        let deadline = Instant::now() + wait;
        loop {
            match self.ws.read() {
                Err(ref error) if would_block(error) => {
                    match tokio::time::timeout_at(deadline, self.tcp.readable()).await {
                        Err(_) => return None,
                        Ok(ready) => ready.expect("socket readable"),
                    }
                }
                other => return Some(other),
            }
        }
    }

    /// The next data message within `wait` (pings and pongs skipped),
    /// parsed as JSON. Panics on a timeout, a close or a binary message.
    pub async fn next_json(&mut self, wait: Duration) -> Value {
        let deadline = Instant::now() + wait;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.recv(left).await {
                None => panic!("no message within {wait:?}"),
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(Message::Text(text))) => {
                    return serde_json::from_str(text.as_str())
                        .unwrap_or_else(|e| panic!("not JSON ({e}): {}", text.as_str()));
                }
                Some(other) => panic!("expected a text message, got {other:?}"),
            }
        }
    }

    /// Waits up to `wait` for the socket to end and says how. Panics on a
    /// data message or when it is still open.
    pub async fn ended(&mut self, wait: Duration) -> Ended {
        let deadline = Instant::now() + wait;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.recv(left).await {
                None => panic!("socket still open after {wait:?}"),
                Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Frame(_))) => {}
                Some(Ok(Message::Close(Some(frame)))) => return Ended::Code(frame.code.into()),
                Some(Ok(Message::Close(None))) => return Ended::NoCode,
                Some(Ok(message)) => panic!("expected the socket to end, got {message:?}"),
                Some(Err(_)) => return Ended::Dropped,
            }
        }
    }

    /// The close code the server ends the socket with, within `WAIT`.
    pub async fn close_code(&mut self) -> Option<u16> {
        match self.ended(WAIT).await {
            Ended::Code(code) => Some(code),
            Ended::NoCode | Ended::Dropped => None,
        }
    }

    /// Asserts that no data message and no close arrives within `wait`
    /// (pings and pongs are fine).
    pub async fn assert_silent(&mut self, wait: Duration) {
        let deadline = Instant::now() + wait;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.recv(left).await {
                None => return,
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(other) => panic!("expected silence for {wait:?}, got {other:?}"),
            }
        }
    }
}
