//! Routes of the places module: place search under `/api/v1`, and the admin
//! catalogue relative to `/api/v1/admin` (mounted by
//! `admin::presentation::routes`).

use axum::Router;
use axum::routing::{get, post};

use crate::modules::places::presentation::handlers;
use crate::state::AppState;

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
}
