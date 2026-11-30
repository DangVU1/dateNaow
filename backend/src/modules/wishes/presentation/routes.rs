//! Routes of the wishes module, merged into `/api/v1` by `crate::routes`.

use axum::Router;
use axum::routing::{get, patch};

use crate::modules::wishes::presentation::handlers;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/wishes",
            get(handlers::list_wishes).post(handlers::create_wish),
        )
        .route(
            "/wishes/{id}",
            patch(handlers::update_wish).delete(handlers::delete_wish),
        )
}
