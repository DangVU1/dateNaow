//! Routes of the partner_notes module, merged into `/api/v1` by
//! `crate::routes`. Axum matches the static `/birthday` segment before the
//! `{id}` capture, so `PUT`/`DELETE .../birthday` never reach the note handlers.

use axum::Router;
use axum::routing::{get, patch, put};

use crate::modules::partner_notes::presentation::handlers;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/partner-notes",
            get(handlers::list_partner_notes).post(handlers::create_partner_note),
        )
        .route(
            "/partner-notes/birthday",
            put(handlers::set_partner_birthday).delete(handlers::clear_partner_birthday),
        )
        .route(
            "/partner-notes/{id}",
            patch(handlers::update_partner_note).delete(handlers::delete_partner_note),
        )
}
