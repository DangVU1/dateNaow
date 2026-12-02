//! Routes of the places module: place search under `/api/v1`, and the admin
//! catalogue relative to `/api/v1/admin` (mounted by
//! `admin::presentation::routes`).

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post, put};

use crate::modules::places::application::photo_format::MAX_PHOTO_BYTES;
use crate::modules::places::presentation::handlers;
use crate::state::AppState;

/// Body limit of the photo upload only: the photo plus room for the
/// multipart headers. Every other route keeps the global 64 KiB (P9); the
/// handler itself rejects a photo over `MAX_PHOTO_BYTES`.
const PHOTO_BODY_LIMIT: usize = MAX_PHOTO_BYTES + 16 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new().route("/places", get(handlers::search_places))
}

pub fn admin_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/places",
            get(handlers::list_places).post(handlers::create_place),
        )
        .route(
            "/places/{id}",
            get(handlers::get_place).patch(handlers::update_place),
        )
        .route("/places/{id}/hide", post(handlers::hide_place))
        .route("/places/{id}/unhide", post(handlers::unhide_place))
        .route(
            "/places/{id}/photo",
            // `layer` wraps only the methods added before it: the larger
            // limit applies to `PUT` alone.
            put(handlers::set_place_photo)
                .layer(DefaultBodyLimit::max(PHOTO_BODY_LIMIT))
                .delete(handlers::remove_place_photo),
        )
}
