//! Routes of the couples module, merged into `/api/v1` by `crate::routes`.

use axum::Router;
use axum::routing::{get, post, put};

use crate::modules::couples::presentation::handlers;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/couple",
            get(handlers::get_my_couple)
                .patch(handlers::update_couple)
                .delete(handlers::unlink),
        )
        .route(
            "/couple/partner-nickname",
            put(handlers::set_partner_nickname),
        )
        .route("/couple/invites", post(handlers::create_invite))
        .route("/couple/redeem", post(handlers::redeem_invite))
        .route("/note-prompts", get(handlers::list_note_prompts))
        .route(
            "/note-prompts/{kind}/answer",
            post(handlers::answer_note_prompt),
        )
}
