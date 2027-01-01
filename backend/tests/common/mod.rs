//! Shared helpers for integration tests: an in-process `TestApp`, a fake clock
//! and the test configuration.
//!
//! Not every helper is used by every test module yet, so dead-code warnings
//! are silenced for this file only.
#![allow(dead_code)]

use std::future::Future;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use chrono::{DateTime, Utc};
use http_body_util::BodyExt;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tokio::sync::Notify;
use tower::ServiceExt;
use uuid::Uuid;

use datenaow::config::{Config, SmtpTls};
use datenaow::modules::auth::application::ports::{EmailSender, OutgoingEmail, SendEmailError};
use datenaow::modules::gifts::domain::GiftWeights;
use datenaow::modules::places::domain::Weights;
use datenaow::routes::with_middleware;
use datenaow::shared::clock::Clock;
use datenaow::{AppState, build_router};

pub mod ws;

/// Peer address that every test request appears to come from.
pub const TEST_PEER_ADDR: ([u8; 4], u16) = ([203, 0, 113, 7], 40000);

/// Prefix of the per-test upload directories under the system temp dir.
const UPLOAD_DIR_PREFIX: &str = "datenaow-test-";

/// Configuration used by every `TestApp`. The pool comes from `#[sqlx::test]`,
/// so `database_url` is never used to connect. Each call gets its own upload
/// directory under the system temp dir (not created here); `TestApp`
/// removes it when dropped.
pub fn test_config() -> Config {
    Config {
        database_url: "postgres://unused-in-tests".to_owned(),
        bind_addr: SocketAddr::from(([127, 0, 0, 1], 0)),
        app_base_url: "http://localhost:5173".to_owned(),
        request_timeout: Duration::from_secs(15),
        // Tests run on real time (no paused tokio clock). Long enough that a
        // busy test machine never misses it; the "no auth message" test sets
        // its own short value.
        ws_auth_timeout: Duration::from_secs(2),
        // The production value: most tests read the socket only now and
        // then, so a short period would drop them. Ping tests set their own.
        ws_ping_period: Duration::from_secs(30),
        jwt_secret: "test-jwt-secret-that-is-at-least-32-bytes".to_owned(),
        access_token_ttl_secs: 900,
        refresh_token_ttl_days: 30,
        // Small Argon2 parameters keep password hashing fast in tests.
        argon2_memory_kib: 1024,
        argon2_iterations: 1,
        argon2_parallelism: 1,
        cookie_secure: false,
        trust_proxy: false,
        smtp_host: "unused-in-tests".to_owned(),
        smtp_port: 1025,
        smtp_tls: SmtpTls::None,
        smtp_credentials: None,
        smtp_from: "dateNaow <no-reply@datenaow.local>".to_owned(),
        reset_token_ttl_mins: 30,
        keyword_user_secret: "test-keyword-user-secret-at-least-32-bytes".to_owned(),
        upload_dir: std::env::temp_dir().join(format!("{UPLOAD_DIR_PREFIX}{}", Uuid::new_v4())),
        place_weights: Weights::default(),
        gift_weights: GiftWeights::default(),
    }
}

/// Removes a test upload directory when dropped, even when the test panics.
/// Only directories made by `test_config` (directly under the system temp
/// dir, named `datenaow-test-*`) are removed, never anything else.
struct UploadDirCleanup(PathBuf);

impl Drop for UploadDirCleanup {
    fn drop(&mut self) {
        let is_test_dir = self.0.parent() == Some(std::env::temp_dir().as_path())
            && self
                .0
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(UPLOAD_DIR_PREFIX));
        if is_test_dir {
            // Missing (nothing was uploaded) is the usual case.
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

/// Longest time `FakeMailer::wait_for` waits for background sends.
const MAIL_WAIT: Duration = Duration::from_secs(2);

/// An `EmailSender` that keeps every email in memory. Emails are sent from a
/// background task, so tests wait for them with `wait_for`.
#[derive(Debug, Default)]
pub struct FakeMailer {
    sent: Mutex<Vec<OutgoingEmail>>,
    attempts: AtomicUsize,
    fail: AtomicBool,
    notify: Notify,
}

impl FakeMailer {
    /// Every email sent so far.
    pub fn sent(&self) -> Vec<OutgoingEmail> {
        self.sent
            .lock()
            .expect("fake mailer mutex poisoned")
            .clone()
    }

    /// Waits up to 2 seconds until at least `n` emails were sent, then returns
    /// all of them (possibly fewer than `n` on timeout).
    pub async fn wait_for(&self, n: usize) -> Vec<OutgoingEmail> {
        self.wait_until(|| self.sent().len() >= n).await;
        self.sent()
    }

    /// Waits up to 2 seconds until at least `n` sends were attempted
    /// (successful or not), then returns the number of attempts.
    pub async fn wait_for_attempts(&self, n: usize) -> usize {
        self.wait_until(|| self.attempts.load(Ordering::SeqCst) >= n)
            .await;
        self.attempts.load(Ordering::SeqCst)
    }

    /// Makes every later send fail.
    pub fn fail_sends(&self, fail: bool) {
        self.fail.store(fail, Ordering::SeqCst);
    }

    async fn wait_until(&self, done: impl Fn() -> bool) {
        let deadline = tokio::time::Instant::now() + MAIL_WAIT;
        loop {
            // Created before the check, and `notify_waiters` wakes every
            // future created earlier, so a send in between is not missed.
            let notified = self.notify.notified();
            if done() {
                return;
            }
            if tokio::time::timeout_at(deadline, notified).await.is_err() {
                return;
            }
        }
    }
}

impl EmailSender for FakeMailer {
    fn send(
        &self,
        email: OutgoingEmail,
    ) -> Pin<Box<dyn Future<Output = Result<(), SendEmailError>> + Send + '_>> {
        Box::pin(async move {
            let result = if self.fail.load(Ordering::SeqCst) {
                Err(SendEmailError::Delivery("fake failure"))
            } else {
                self.sent
                    .lock()
                    .expect("fake mailer mutex poisoned")
                    .push(email);
                Ok(())
            };
            self.attempts.fetch_add(1, Ordering::SeqCst);
            self.notify.notify_waiters();
            result
        })
    }
}

/// A pool that never connects unless a query runs. For tests that exercise
/// the HTTP stack only and therefore use `#[tokio::test]`, not `#[sqlx::test]`.
pub fn lazy_pool() -> PgPool {
    PgPoolOptions::new()
        .connect_lazy("postgres://unused:unused@127.0.0.1:1/unused")
        .expect("valid lazy pool URL")
}

/// The default start time of `FakeClock`: 2026-11-25T09:00:00Z.
pub fn default_start() -> DateTime<Utc> {
    "2026-11-25T09:00:00Z"
        .parse()
        .expect("valid RFC 3339 timestamp")
}

/// A clock that only moves when the test calls `advance`.
#[derive(Debug)]
pub struct FakeClock {
    now: Mutex<DateTime<Utc>>,
}

impl FakeClock {
    pub fn new(start: DateTime<Utc>) -> Self {
        Self {
            now: Mutex::new(start),
        }
    }

    pub fn advance(&self, by: chrono::Duration) {
        let mut now = self.now.lock().expect("fake clock mutex poisoned");
        *now += by;
    }

    /// Moves the clock to `at`, forwards or back.
    pub fn set(&self, at: DateTime<Utc>) {
        *self.now.lock().expect("fake clock mutex poisoned") = at;
    }
}

impl Default for FakeClock {
    fn default() -> Self {
        Self::new(default_start())
    }
}

impl Clock for FakeClock {
    fn now(&self) -> DateTime<Utc> {
        *self.now.lock().expect("fake clock mutex poisoned")
    }
}

/// The real `AppState` with a fake clock and a fake mailer.
fn test_state(pool: PgPool, config: Config) -> (AppState, Arc<FakeClock>, Arc<FakeMailer>) {
    install_placeholder_subscriber();
    let clock = Arc::new(FakeClock::default());
    let mailer = Arc::new(FakeMailer::default());
    let state =
        AppState::new(config, pool, clock.clone(), mailer.clone()).expect("build app state");
    (state, clock, mailer)
}

/// The application router wired to a test database, called in-process.
pub struct TestApp {
    router: Router,
    /// The state behind `router`, for tests that call services directly.
    pub state: AppState,
    pub clock: Arc<FakeClock>,
    pub mailer: Arc<FakeMailer>,
    _upload_dir: UploadDirCleanup,
}

impl TestApp {
    pub fn new(pool: PgPool) -> Self {
        Self::with_config(pool, test_config())
    }

    pub fn with_config(pool: PgPool, config: Config) -> Self {
        let upload_dir = UploadDirCleanup(config.upload_dir.clone());
        let (state, clock, mailer) = test_state(pool, config);
        let router =
            build_router(state.clone()).layer(MockConnectInfo(SocketAddr::from(TEST_PEER_ADDR)));
        Self {
            router,
            state,
            clock,
            mailer,
            _upload_dir: upload_dir,
        }
    }

    /// Mounts test-only `routes` (at the root, not under `/api/v1`) on the
    /// real middleware stack, e.g. to probe extractors or the timeout.
    pub fn with_routes(pool: PgPool, config: Config, routes: Router<AppState>) -> Self {
        let upload_dir = UploadDirCleanup(config.upload_dir.clone());
        let (state, clock, mailer) = test_state(pool, config);
        let router = with_middleware(routes, state.clone())
            .layer(MockConnectInfo(SocketAddr::from(TEST_PEER_ADDR)));
        Self {
            router,
            state,
            clock,
            mailer,
            _upload_dir: upload_dir,
        }
    }

    pub fn get(&self, path: &str) -> TestRequest {
        self.request(Method::GET, path)
    }

    pub fn post(&self, path: &str) -> TestRequest {
        self.request(Method::POST, path)
    }

    pub fn patch(&self, path: &str) -> TestRequest {
        self.request(Method::PATCH, path)
    }

    pub fn put(&self, path: &str) -> TestRequest {
        self.request(Method::PUT, path)
    }

    pub fn delete(&self, path: &str) -> TestRequest {
        self.request(Method::DELETE, path)
    }

    /// `POST /api/v1/auth/register` with the given email and password.
    pub async fn register(&self, email: &str, password: &str) -> TestResponse {
        self.post("/api/v1/auth/register")
            .json(&serde_json::json!({ "email": email, "password": password }))
            .send()
            .await
    }

    /// Links two signed-in users through the API: `a_token`'s user creates
    /// an invite (`POST /api/v1/couple/invites`) and `b_token`'s user redeems
    /// it (`POST /api/v1/couple/redeem`). Panics unless both succeed.
    pub async fn link(&self, a_token: &str, b_token: &str) {
        let invite = self
            .post("/api/v1/couple/invites")
            .bearer(a_token)
            .send()
            .await;
        assert_eq!(invite.status, StatusCode::CREATED, "{}", invite.text);
        let code = invite.body["code"]
            .as_str()
            .expect("code is a string")
            .to_owned();
        let redeemed = self
            .post("/api/v1/couple/redeem")
            .bearer(b_token)
            .json(&serde_json::json!({ "code": code }))
            .send()
            .await;
        assert_eq!(redeemed.status, StatusCode::CREATED, "{}", redeemed.text);
    }

    fn request(&self, method: Method, path: &str) -> TestRequest {
        TestRequest {
            router: self.router.clone(),
            method,
            path: path.to_owned(),
            headers: Vec::new(),
            cookies: Vec::new(),
            body: None,
            peer: None,
        }
    }
}

/// A request being built; call `send` to run it through the router.
pub struct TestRequest {
    router: Router,
    method: Method,
    path: String,
    headers: Vec<(String, String)>,
    cookies: Vec<String>,
    body: Option<Vec<u8>>,
    peer: Option<SocketAddr>,
}

impl TestRequest {
    /// Sets a JSON body and `Content-Type: application/json`.
    pub fn json(mut self, value: &serde_json::Value) -> Self {
        let bytes = serde_json::to_vec(value).expect("serialize JSON body");
        self.headers.push((
            header::CONTENT_TYPE.as_str().to_owned(),
            "application/json".to_owned(),
        ));
        self.body = Some(bytes);
        self
    }

    /// Sets a raw body without touching any header, for malformed or
    /// oversized payloads.
    pub fn body(mut self, bytes: impl Into<Vec<u8>>) -> Self {
        self.body = Some(bytes.into());
        self
    }

    /// Sets a `multipart/form-data` body made of `parts` and its
    /// `Content-Type` header.
    pub fn multipart(mut self, parts: &[Part<'_>]) -> Self {
        let (content_type, body) = multipart_body(parts);
        self.headers
            .push((header::CONTENT_TYPE.as_str().to_owned(), content_type));
        self.body = Some(body);
        self
    }

    /// Sets `Authorization: Bearer <token>`.
    pub fn bearer(self, token: &str) -> Self {
        self.header(header::AUTHORIZATION.as_str(), &format!("Bearer {token}"))
    }

    /// Adds a cookie pair such as `"dn_refresh=abc"`; several calls are joined
    /// into one `Cookie` header.
    pub fn cookie(mut self, pair: &str) -> Self {
        self.cookies.push(pair.to_owned());
        self
    }

    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    /// Makes this request come from `addr` instead of `TEST_PEER_ADDR`. A real
    /// `ConnectInfo` extension takes precedence over `MockConnectInfo`.
    pub fn peer(mut self, addr: SocketAddr) -> Self {
        self.peer = Some(addr);
        self
    }

    pub async fn send(self) -> TestResponse {
        let mut builder = Request::builder().method(self.method).uri(&self.path);
        for (name, value) in &self.headers {
            builder = builder.header(name, value);
        }
        if !self.cookies.is_empty() {
            builder = builder.header(header::COOKIE, self.cookies.join("; "));
        }
        let body = self.body.map(Body::from).unwrap_or_else(Body::empty);
        let mut request = builder.body(body).expect("build test request");
        if let Some(addr) = self.peer {
            request.extensions_mut().insert(ConnectInfo(addr));
        }

        let response = self
            .router
            .oneshot(request)
            .await
            .expect("router is infallible");

        let status = response.status();
        let headers = response.headers().clone();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("read response body")
            .to_bytes();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let body = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);

        TestResponse {
            status,
            headers,
            body,
            text,
            bytes: bytes.to_vec(),
        }
    }
}

/// A finished response. `body` is `Value::Null` when the body is not JSON.
#[derive(Debug)]
pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: serde_json::Value,
    pub text: String,
    /// The raw body, for binary responses such as photos.
    pub bytes: Vec<u8>,
}

impl TestResponse {
    /// The whole `Set-Cookie` header value for the named cookie, attributes included.
    pub fn set_cookie(&self, name: &str) -> Option<String> {
        let prefix = format!("{name}=");
        self.headers
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .find(|value| value.starts_with(&prefix))
            .map(str::to_owned)
    }

    /// Only the value of the named cookie from its `Set-Cookie` header.
    pub fn cookie_value(&self, name: &str) -> Option<String> {
        let header = self.set_cookie(name)?;
        let pair = header.split(';').next()?;
        pair.split_once('=').map(|(_, value)| value.to_owned())
    }
}

/// One part of a `multipart/form-data` body.
pub struct Part<'a> {
    pub name: &'a str,
    /// The `filename` parameter; `None` for a plain form field.
    pub filename: Option<&'a str>,
    pub content_type: &'a str,
    pub data: &'a [u8],
}

impl<'a> Part<'a> {
    /// A file part named `photo`, as the admin page sends it.
    pub fn photo(filename: &'a str, content_type: &'a str, data: &'a [u8]) -> Self {
        Self {
            name: "photo",
            filename: Some(filename),
            content_type,
            data,
        }
    }
}

/// Boundary of every test multipart body; never occurs in test data.
const MULTIPART_BOUNDARY: &str = "datenaow-test-boundary-5c1e";

/// The `Content-Type` header value and the body of a multipart request.
pub fn multipart_body(parts: &[Part<'_>]) -> (String, Vec<u8>) {
    let mut body = Vec::new();
    for part in parts {
        body.extend_from_slice(format!("--{MULTIPART_BOUNDARY}\r\n").as_bytes());
        let disposition = match part.filename {
            Some(filename) => format!(
                "Content-Disposition: form-data; name=\"{}\"; filename=\"{filename}\"\r\n",
                part.name
            ),
            None => format!("Content-Disposition: form-data; name=\"{}\"\r\n", part.name),
        };
        body.extend_from_slice(disposition.as_bytes());
        body.extend_from_slice(format!("Content-Type: {}\r\n\r\n", part.content_type).as_bytes());
        body.extend_from_slice(part.data);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{MULTIPART_BOUNDARY}--\r\n").as_bytes());
    (
        format!("multipart/form-data; boundary={MULTIPART_BOUNDARY}"),
        body,
    )
}

/// Collects formatted log lines in memory, for tests that check what the
/// request log contains.
#[derive(Clone, Default)]
pub struct CapturedLogs(Arc<Mutex<Vec<u8>>>);

impl CapturedLogs {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().expect("logs mutex")).into_owned()
    }
}

impl std::io::Write for CapturedLogs {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("logs mutex").extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for CapturedLogs {
    type Writer = Self;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// Installs, once per process, a global subscriber that records nothing
/// but answers "sometimes" for every log site. Every `TestApp` calls it.
///
/// Why: `tracing` caches per log site whether it is enabled. While a test
/// that captures logs (`set_default` with its own subscriber) is the only
/// live subscriber, `tracing` asks just that one, but from the thread that
/// first reaches the log site. When that is another test's thread, whose
/// own default is "no subscriber", the site is cached as "never" and the
/// capturing test sees no log line. With this global subscriber the answer
/// is "sometimes", so each event asks the subscriber of its own thread.
pub fn install_placeholder_subscriber() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // An error means a global subscriber is already set: nothing to do.
        let _ = tracing::subscriber::set_global_default(PlaceholderSubscriber);
    });
}

/// See [`install_placeholder_subscriber`].
struct PlaceholderSubscriber;

impl tracing::Subscriber for PlaceholderSubscriber {
    fn register_callsite(
        &self,
        _: &'static tracing::Metadata<'static>,
    ) -> tracing::subscriber::Interest {
        tracing::subscriber::Interest::sometimes()
    }

    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        false
    }

    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}

    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}

    fn event(&self, _: &tracing::Event<'_>) {}

    fn enter(&self, _: &tracing::span::Id) {}

    fn exit(&self, _: &tracing::span::Id) {}
}
