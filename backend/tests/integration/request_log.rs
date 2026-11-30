//! The request log written by the shared middleware stack: it names the path,
//! never the query string (search text, later coordinates).

use std::io;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::http::StatusCode;
use axum::routing::get;
use datenaow::AppState;
use tracing_subscriber::fmt::MakeWriter;

use crate::common::{TestApp, lazy_pool, test_config};

/// Collects formatted log lines in memory.
#[derive(Clone, Default)]
struct CapturedLogs(Arc<Mutex<Vec<u8>>>);

impl CapturedLogs {
    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().expect("logs mutex")).into_owned()
    }
}

impl io::Write for CapturedLogs {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().expect("logs mutex").extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for CapturedLogs {
    type Writer = Self;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

#[tokio::test]
async fn request_log_has_the_path_but_not_the_query() {
    let routes: Router<AppState> = Router::new().route("/probe-log", get(|| async { "ok" }));
    let app = TestApp::with_routes(lazy_pool(), test_config(), routes);
    let logs = CapturedLogs::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(logs.clone())
        .with_ansi(false)
        .with_max_level(tracing::Level::TRACE)
        .finish();

    let res = {
        // Current-thread runtime: the guard covers the whole request.
        let _guard = tracing::subscriber::set_default(subscriber);
        app.get("/probe-log?q=CANARYQ&lat=10.77").send().await
    };

    assert_eq!(res.status, StatusCode::OK);
    let logged = logs.text();
    assert!(logged.contains("path=/probe-log"), "{logged}");
    assert!(!logged.contains("CANARYQ"), "log leaks the query: {logged}");
    assert!(!logged.contains("10.77"), "log leaks the query: {logged}");
}
