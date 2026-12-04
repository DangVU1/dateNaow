//! Routes of the date plans module, merged into `/api/v1` by
//! `crate::routes` (with `Cache-Control: no-store`, P43).

use axum::Router;
use axum::routing::{get, put};

use crate::modules::date_plans::presentation::handlers;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/date-plans",
            get(handlers::list_plans).post(handlers::create_plan),
        )
        .route(
            "/date-plans/{id}",
            get(handlers::get_plan)
                .patch(handlers::update_plan)
                .delete(handlers::cancel_plan),
        )
        .route(
            "/date-plans/{id}/my-gift-budget",
            put(handlers::set_gift_budget),
        )
        .route("/date-plans/{id}/my-location", put(handlers::set_location))
        .route(
            "/date-plans/{id}/suggestions",
            get(handlers::get_suggestions),
        )
        .route("/areas", get(handlers::list_areas))
}
