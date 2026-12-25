//! Routes of the gifts module: the gift suggestion routes and the cat's
//! next bubble, merged into
//! `/api/v1` by `crate::routes` (with `Cache-Control: no-store`, P63), and
//! the admin routes, relative to `/api/v1/admin` (mounted by
//! `admin::presentation::routes`).

use axum::Router;
use axum::routing::{get, post, put};

use crate::modules::gifts::presentation::handlers;
use crate::state::AppState;

/// Occasion keys travel in bodies only, never in paths (P59).
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/gifts/occasions", get(handlers::list_occasions))
        .route("/gifts/budget", put(handlers::set_occasion_budget))
        .route("/gifts/suggestion", post(handlers::suggest_gift))
        .route("/gifts/answer", post(handlers::answer_gift))
        .route("/cat/next", post(handlers::next_cat_bubble))
}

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
