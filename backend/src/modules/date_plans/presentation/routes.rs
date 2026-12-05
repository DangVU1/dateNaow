//! Routes of the date plans module, merged into `/api/v1` by
//! `crate::routes` (with `Cache-Control: no-store`, P43).

use axum::Router;
use axum::routing::{delete, get, post, put};

use crate::modules::date_plans::presentation::{handlers, ws};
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
        .route("/date-plans/{id}/items", post(handlers::add_item))
        .route("/date-plans/{id}/picks", post(handlers::propose_pick))
        .route(
            "/date-plans/{id}/picks/{pick_id}",
            delete(handlers::withdraw_pick),
        )
        .route(
            "/date-plans/{id}/picks/{pick_id}/respond",
            post(handlers::respond_pick),
        )
        .route("/date-plans/{id}/confirm", post(handlers::confirm_place))
        // WebSocket (P42). It stays inside the shared middleware: the
        // request timeout only bounds the handshake, up to the 101 response.
        .route("/date-plans/{id}/ws", get(ws::plan_socket))
        .route("/areas", get(handlers::list_areas))
}
