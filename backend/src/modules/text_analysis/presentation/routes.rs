//! Admin routes of the text_analysis module, relative to `/api/v1/admin`.

use axum::Router;
use axum::routing::{delete, get, patch};

use crate::modules::text_analysis::presentation::handlers;
use crate::state::AppState;

pub fn admin_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/keywords",
            get(handlers::list_keywords).post(handlers::create_keyword),
        )
        .route(
            "/keywords/{id}",
            patch(handlers::update_keyword).delete(handlers::delete_keyword),
        )
        .route(
            "/unrecognized-keywords",
            get(handlers::list_unrecognized_keywords),
        )
        .route(
            "/unrecognized-keywords/{id}",
            delete(handlers::dismiss_unrecognized_keyword),
        )
}
