//! Top-level router: every API route lives under `/api/v1`, and uploaded
//! place photos under `/media/places`, all wrapped in the shared middleware
//! stack.

use axum::body::Body;
use axum::error_handling::HandleErrorLayer;
use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderValue, Request, StatusCode, header};
use axum::response::Response;
use axum::routing::get;
use axum::{BoxError, Router, middleware};
use tower::ServiceBuilder;
use tower::timeout::TimeoutLayer;
use tower::timeout::error::Elapsed;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::{DefaultOnResponse, TraceLayer};
use tracing::{Level, Span};

use crate::modules::places::infrastructure::PLACE_PHOTOS_SUBDIR;
use crate::modules::{
    admin, auth, couples, date_plans, gifts, partner_notes, places, users, wishes,
};
use crate::shared::error::ApiError;
use crate::shared::{health, openapi};
use crate::state::AppState;

/// Maximum request body size (P9). Routes that accept uploads raise it locally.
const MAX_BODY_BYTES: usize = 65_536;

/// Cache rule of photo files: a file never changes under its name (every
/// upload gets a new random name), so browsers may keep it for a year.
const MEDIA_CACHE_CONTROL: &str = "public, max-age=31536000, immutable";

pub fn build_router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(health::health))
        .route("/openapi.json", get(openapi::openapi_json))
        .nest(
            "/auth",
            auth::presentation::routes().layer(middleware::map_response(no_store)),
        )
        .merge(users::presentation::routes().layer(middleware::map_response(no_store)))
        .merge(partner_notes::presentation::routes().layer(middleware::map_response(no_store)))
        .merge(wishes::presentation::routes().layer(middleware::map_response(no_store)))
        .merge(couples::presentation::routes().layer(middleware::map_response(no_store)))
        .merge(places::presentation::routes().layer(middleware::map_response(no_store)))
        .merge(date_plans::presentation::routes().layer(middleware::map_response(no_store)))
        .merge(gifts::presentation::routes().layer(middleware::map_response(no_store)))
        .merge(admin::presentation::routes().layer(middleware::map_response(no_store)))
        // Unknown paths under /api/v1 answer with the JSON envelope.
        .fallback(|| async { ApiError::NotFound })
        // So does a known path with the wrong method (#17); axum keeps the
        // `Allow` header. Applies only to routes added above, so it stays last.
        .method_not_allowed_fallback(|| async { ApiError::MethodNotAllowed });

    // Place photos from `UPLOAD_DIR/places` (P39), served without signing
    // in: they show public places, under random names. `ServeDir` answers
    // 404 for a missing file and for any path that leaves the directory
    // (`..`, encoded or not). Every response gets `nosniff`, so a browser
    // never treats a file as anything but its image type; only found files
    // (2xx, 304) get the long cache rule. No `no_store` here.
    let media = ServiceBuilder::new()
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::CACHE_CONTROL,
            |response: &Response<_>| {
                let status = response.status();
                (status.is_success() || status == StatusCode::NOT_MODIFIED)
                    .then(|| HeaderValue::from_static(MEDIA_CACHE_CONTROL))
            },
        ))
        .service(ServeDir::new(
            state.config.upload_dir.join(PLACE_PHOTOS_SUBDIR),
        ));

    with_middleware(
        Router::new()
            .nest("/api/v1", api)
            .nest_service("/media/places", media),
        state,
    )
}

/// Wraps `routes` in the shared middleware stack and attaches the state.
/// Public so integration tests can mount probe routes on the real stack.
pub fn with_middleware(routes: Router<AppState>, state: AppState) -> Router {
    // One ServiceBuilder so the layers run in the order written, outermost first.
    let middleware = ServiceBuilder::new()
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(request_span)
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(HandleErrorLayer::new(handle_middleware_error))
        .layer(TimeoutLayer::new(state.config.request_timeout));

    routes
        // Read by axum's body extractors; returns a rejection instead of a
        // non-JSON 413 like tower-http's RequestBodyLimitLayer would.
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(middleware)
        .with_state(state)
}

/// Span for each request, carrying the request id set by `SetRequestIdLayer`.
/// Only the path is logged: the query string can hold search text or, later,
/// coordinates.
fn request_span(request: &Request<Body>) -> Span {
    let request_id = request
        .headers()
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("-");
    tracing::info_span!(
        "request",
        request_id = %request_id,
        method = %request.method(),
        path = %request.uri().path(),
    )
}

/// Sets `Cache-Control: no-store` (P2), replacing any existing value, on every
/// response of the routes it wraps (tokens and account data must not be cached).
/// Errors from extractors inside those routes get it too.
pub async fn no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// Converts errors from fallible middleware (the timeout) into the JSON envelope.
async fn handle_middleware_error(error: BoxError) -> ApiError {
    if error.is::<Elapsed>() {
        ApiError::Timeout
    } else {
        ApiError::Internal(anyhow::anyhow!(error).context("unhandled middleware error"))
    }
}
