//! Admin routes of the gifts module, relative to `/api/v1/admin` (mounted by
//! `admin::presentation::routes`).

use axum::Router;
use axum::routing::{get, post};

use crate::modules::gifts::presentation::handlers;
use crate::state::AppState;

pub fn admin_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/gift-ideas",
            get(handlers::list_gift_ideas).post(handlers::create_gift_idea),
        )
        .route(
            "/gift-ideas/{id}",
            get(handlers::get_gift_idea).patch(handlers::update_gift_idea),
        )
        .route("/gift-ideas/{id}/hide", post(handlers::hide_gift_idea))
        .route("/gift-ideas/{id}/unhide", post(handlers::unhide_gift_idea))
        .route("/gift-types", get(handlers::list_gift_types))
}
