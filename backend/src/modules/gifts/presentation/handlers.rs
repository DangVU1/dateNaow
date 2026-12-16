//! HTTP handlers of the gift idea admin API under `/api/v1/admin`. Thin:
//! `AdminActor` re-reads the role from the database (401 without a valid
//! token, 403 for a non-admin), and every admin use case checks it again
//! (P29).

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use crate::modules::admin::presentation::extractors::AdminActor;
use crate::modules::gifts::application::create_gift_idea::CreateGiftIdeaCommand;
use crate::modules::gifts::application::get_gift_idea_admin::GetGiftIdeaAdminQuery;
use crate::modules::gifts::application::list_gift_ideas_admin::ListGiftIdeasAdminQuery;
use crate::modules::gifts::application::list_gift_types::ListGiftTypesQuery;
use crate::modules::gifts::application::set_gift_idea_hidden::SetGiftIdeaHiddenCommand;
use crate::modules::gifts::application::update_gift_idea::UpdateGiftIdeaCommand;
use crate::modules::gifts::presentation::dto::{
    AdminGiftIdeaListResponse, AdminGiftIdeaResponse, AdminGiftIdeasParams, GiftIdeaRequest,
    GiftTypesResponse,
};
use crate::shared::actor::Actor;
use crate::shared::error::{ApiError, ErrorResponse};
use crate::shared::extract::{QueryParams, ValidatedJson};
use crate::state::AppState;

/// A gift idea id from the path. Anything that is not a UUID becomes the nil
/// UUID, which is never an id (ids come from `uuidv7()`), so it answers 404
/// like any unknown id; a PATCH body is still validated first.
fn idea_id(path: Result<Path<String>, PathRejection>) -> Uuid {
    path.ok()
        .and_then(|Path(raw)| raw.parse().ok())
        .unwrap_or(Uuid::nil())
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/gift-ideas",
    tag = "admin",
    security(("bearer_auth" = [])),
    params(AdminGiftIdeasParams),
    responses(
        (status = 200, description = "One page of the gift idea catalogue, hidden ideas included, ordered by name", body = AdminGiftIdeaListResponse),
        (status = 400, description = "`invalid_query`: the query string cannot be read (e.g. a repeated parameter)", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`: the account is not an admin", body = ErrorResponse),
        (status = 422, description = "`q`: `invalid` or `too_long`; `hidden`: `invalid_choice`; `page`, `per_page`: `invalid` or `out_of_range`", body = ErrorResponse),
    )
)]
pub async fn list_gift_ideas(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    QueryParams(params): QueryParams<AdminGiftIdeasParams>,
) -> Result<Json<AdminGiftIdeaListResponse>, ApiError> {
    let paged = state
        .admin_gifts
        .list
        .execute(ListGiftIdeasAdminQuery {
            actor,
            q: params.q,
            hidden: params.hidden,
            page: params.page,
            per_page: params.per_page,
        })
        .await?;
    Ok(Json(paged.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/gift-ideas",
    tag = "admin",
    security(("bearer_auth" = [])),
    request_body = GiftIdeaRequest,
    responses(
        (status = 201, description = "Gift idea added, visible", body = AdminGiftIdeaResponse),
        (status = 400, description = "`invalid_json`: malformed JSON, wrong type or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
        (status = 422, description = "Per field: `name` (`required`, `too_long`); `gift_type` (`invalid`: a control character, `too_long`); `price_min_vnd` (`required`, `out_of_range`); `price_max_vnd` (`required`, `out_of_range`, `min_above_max`); `tags` (`too_many_tags`, `invalid_tag`); `occasions` (`invalid_occasion`)", body = ErrorResponse),
    )
)]
pub async fn create_gift_idea(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    ValidatedJson(request): ValidatedJson<GiftIdeaRequest>,
) -> Result<(StatusCode, Json<AdminGiftIdeaResponse>), ApiError> {
    let idea = state
        .admin_gifts
        .create
        .execute(CreateGiftIdeaCommand {
            actor,
            input: request.into(),
        })
        .await?;
    Ok((StatusCode::CREATED, Json(idea.into())))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/gift-ideas/{id}",
    tag = "admin",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Gift idea id (UUID)")),
    responses(
        (status = 200, description = "The gift idea, hidden or not", body = AdminGiftIdeaResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
        (status = 404, description = "`not_found`", body = ErrorResponse),
    )
)]
pub async fn get_gift_idea(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    path: Result<Path<String>, PathRejection>,
) -> Result<Json<AdminGiftIdeaResponse>, ApiError> {
    let idea = state
        .admin_gifts
        .get
        .execute(GetGiftIdeaAdminQuery {
            actor,
            id: idea_id(path),
        })
        .await?;
    Ok(Json(idea.into()))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/gift-ideas/{id}",
    tag = "admin",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Gift idea id (UUID)")),
    request_body = GiftIdeaRequest,
    responses(
        (status = 200, description = "Gift idea replaced: every field. The hidden state stays", body = AdminGiftIdeaResponse),
        (status = 400, description = "`invalid_json`", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
        (status = 404, description = "`not_found`", body = ErrorResponse),
        (status = 422, description = "Same field codes as `POST`", body = ErrorResponse),
    )
)]
pub async fn update_gift_idea(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    path: Result<Path<String>, PathRejection>,
    ValidatedJson(request): ValidatedJson<GiftIdeaRequest>,
) -> Result<Json<AdminGiftIdeaResponse>, ApiError> {
    let idea = state
        .admin_gifts
        .update
        .execute(UpdateGiftIdeaCommand {
            actor,
            id: idea_id(path),
            input: request.into(),
        })
        .await?;
    Ok(Json(idea.into()))
}

async fn set_hidden(
    state: &AppState,
    actor: Actor,
    path: Result<Path<String>, PathRejection>,
    hidden: bool,
) -> Result<Json<AdminGiftIdeaResponse>, ApiError> {
    let idea = state
        .admin_gifts
        .set_hidden
        .execute(SetGiftIdeaHiddenCommand {
            actor,
            id: idea_id(path),
            hidden,
        })
        .await?;
    Ok(Json(idea.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/gift-ideas/{id}/hide",
    tag = "admin",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Gift idea id (UUID)")),
    responses(
        (status = 200, description = "Gift idea hidden: never suggested again. Hiding a hidden idea changes nothing", body = AdminGiftIdeaResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
        (status = 404, description = "`not_found`", body = ErrorResponse),
    )
)]
pub async fn hide_gift_idea(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    path: Result<Path<String>, PathRejection>,
) -> Result<Json<AdminGiftIdeaResponse>, ApiError> {
    set_hidden(&state, actor, path, true).await
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/gift-ideas/{id}/unhide",
    tag = "admin",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Gift idea id (UUID)")),
    responses(
        (status = 200, description = "Gift idea visible again. Showing a visible idea changes nothing", body = AdminGiftIdeaResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
        (status = 404, description = "`not_found`", body = ErrorResponse),
    )
)]
pub async fn unhide_gift_idea(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    path: Result<Path<String>, PathRejection>,
) -> Result<Json<AdminGiftIdeaResponse>, ApiError> {
    set_hidden(&state, actor, path, false).await
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/gift-types",
    tag = "admin",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "The distinct gift names of the keyword dictionary, sorted: the gift types an idea may have", body = GiftTypesResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
    )
)]
pub async fn list_gift_types(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
) -> Result<Json<GiftTypesResponse>, ApiError> {
    let items = state
        .admin_gifts
        .list_types
        .execute(ListGiftTypesQuery { actor })
        .await?;
    Ok(Json(GiftTypesResponse { items }))
}
