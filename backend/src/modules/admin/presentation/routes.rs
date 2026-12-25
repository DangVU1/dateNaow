//! Every admin route, nested under `/admin` and merged into `/api/v1` by
//! `crate::routes`. Each handler takes `AdminActor`, and each admin use case
//! calls `actor.require_admin()` again (P29).

use axum::Router;

use crate::modules::{gifts, places, text_analysis};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new().nest(
        "/admin",
        text_analysis::presentation::admin_routes()
            .merge(places::presentation::admin_routes())
            .merge(gifts::presentation::admin_routes()),
    )
}
