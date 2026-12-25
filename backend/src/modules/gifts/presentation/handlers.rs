//! HTTP handlers of the gift idea admin API under `/api/v1/admin` and of
//! the gift suggestion API under `/api/v1/gifts` (Task 6). Thin: for the
//! admin API, `AdminActor` re-reads the role from the database (401 without
//! a valid token, 403 for a non-admin), and every admin use case checks it
//! again (P29); the gift API acts on the signed-in user only
//! (`CurrentUser`), with the occasion key in the body, never in the path
//! or query (P59), and every permission check in the use cases. The cat's
//! next bubble (Task 7) works the same way.

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use crate::modules::admin::presentation::extractors::AdminActor;
use crate::modules::auth::presentation::extractors::CurrentUser;
use crate::modules::gifts::application::answer_gift::AnswerGiftCommand;
use crate::modules::gifts::application::create_gift_idea::CreateGiftIdeaCommand;
use crate::modules::gifts::application::get_gift_idea_admin::GetGiftIdeaAdminQuery;
use crate::modules::gifts::application::list_gift_ideas_admin::ListGiftIdeasAdminQuery;
use crate::modules::gifts::application::list_gift_types::ListGiftTypesQuery;
use crate::modules::gifts::application::list_occasions::ListOccasionsQuery;
use crate::modules::gifts::application::next_cat_bubble::NextCatBubbleCommand;
use crate::modules::gifts::application::set_gift_idea_hidden::SetGiftIdeaHiddenCommand;
use crate::modules::gifts::application::set_occasion_budget::SetOccasionBudgetCommand;
use crate::modules::gifts::application::suggest_gift::SuggestGiftCommand;
use crate::modules::gifts::application::update_gift_idea::UpdateGiftIdeaCommand;
use crate::modules::gifts::presentation::dto::{
    AdminGiftIdeaListResponse, AdminGiftIdeaResponse, AdminGiftIdeasParams, CatNextRequest,
    CatNextResponse, GiftAnswerRequest, GiftIdeaRequest, GiftOccasionsResponse,
    GiftSuggestionRequest, GiftSuggestionResponse, GiftTypesResponse, OccasionBudgetRequest,
    OccasionBudgetResponse,
};
use crate::shared::actor::Actor;
use crate::shared::error::{ApiError, ErrorResponse, FieldErrors};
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

#[utoipa::path(
    get,
    path = "/api/v1/gifts/occasions",
    tag = "gifts",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "The caller's calendar occasions of the next 365 days, by date then key: every holiday (no gender rule for a manual ask, O12), the partner's birthday from the caller's own notes, the current couple's anniversary; each with the caller's own budget", body = GiftOccasionsResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
    )
)]
pub async fn list_occasions(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
) -> Result<Json<GiftOccasionsResponse>, ApiError> {
    let items = state
        .gifts
        .list_occasions
        .execute(ListOccasionsQuery { actor })
        .await?;
    Ok(Json(GiftOccasionsResponse {
        items: items.into_iter().map(Into::into).collect(),
    }))
}

#[utoipa::path(
    put,
    path = "/api/v1/gifts/budget",
    tag = "gifts",
    security(("bearer_auth" = [])),
    request_body = OccasionBudgetRequest,
    responses(
        (status = 200, description = "The caller's own gift budget for the occasion, as stored (`null`: deleted). A plan occasion, or a calendar occasion on the day of a plan the caller sees (the earliest, then the lowest id), stores it as the caller's gift budget of that plan, silently (no WebSocket notice). Nobody else ever sees it", body = OccasionBudgetResponse),
        (status = 400, description = "`invalid_json`: malformed JSON, wrong type or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: not one of the caller's occasions (a plan the caller may not see, a date that is not the occasion's, a casual date other than today)", body = ErrorResponse),
        (status = 409, description = "`plan_closed`: the plan has started or was cancelled", body = ErrorResponse),
        (status = 422, description = "`occasion`: `invalid` (not an occasion key); `amount_vnd`: `required` when missing, `out_of_range` outside 0 - 100 000 000", body = ErrorResponse),
    )
)]
pub async fn set_occasion_budget(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    ValidatedJson(request): ValidatedJson<OccasionBudgetRequest>,
) -> Result<Json<OccasionBudgetResponse>, ApiError> {
    let Some(amount_vnd) = request.amount_vnd else {
        let mut fields = FieldErrors::new();
        fields.insert("amount_vnd".to_owned(), vec!["required".to_owned()]);
        return Err(ApiError::Validation(fields));
    };
    let stored = state
        .gifts
        .set_budget
        .execute(SetOccasionBudgetCommand {
            actor,
            occasion: request.occasion,
            amount_vnd,
        })
        .await?;
    Ok(Json(OccasionBudgetResponse { amount_vnd: stored }))
}

#[utoipa::path(
    post,
    path = "/api/v1/gifts/suggestion",
    tag = "gifts",
    security(("bearer_auth" = [])),
    request_body = GiftSuggestionRequest,
    responses(
        (status = 200, description = "The next gift for the occasion (spec §7.4): only its name, price and main reason", body = GiftSuggestionResponse),
        (status = 400, description = "`invalid_json`: malformed JSON, wrong type or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: not one of the caller's occasions", body = ErrorResponse),
        (status = 409, description = "`plan_closed`: the plan has started or was cancelled; `budget_required`: set the occasion's budget first", body = ErrorResponse),
        (status = 422, description = "`occasion`: `invalid`", body = ErrorResponse),
        (status = 429, description = "`rate_limited`: more than 30 suggestions in 10 minutes; see `Retry-After`", body = ErrorResponse),
    )
)]
pub async fn suggest_gift(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    ValidatedJson(request): ValidatedJson<GiftSuggestionRequest>,
) -> Result<Json<GiftSuggestionResponse>, ApiError> {
    let suggestion = state
        .gifts
        .suggest
        .execute(SuggestGiftCommand {
            actor,
            occasion: request.occasion,
            restart: request.restart,
        })
        .await?;
    Ok(Json(GiftSuggestionResponse {
        suggestion: suggestion.map(Into::into),
    }))
}

#[utoipa::path(
    post,
    path = "/api/v1/gifts/answer",
    tag = "gifts",
    security(("bearer_auth" = [])),
    request_body = GiftAnswerRequest,
    responses(
        (status = 204, description = "Answer stored; only the caller ever sees it"),
        (status = 400, description = "`invalid_json`: malformed JSON, wrong type or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: not one of the caller's occasions", body = ErrorResponse),
        (status = 409, description = "`plan_closed`: the plan has started or was cancelled; `no_suggestion`: `chosen` while no gift is being shown", body = ErrorResponse),
        (status = 422, description = "`occasion`: `invalid`; `answer`: `invalid_choice` (unknown), `invalid` (`dismiss` or `ready` for a plan or casual occasion)", body = ErrorResponse),
    )
)]
pub async fn answer_gift(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    ValidatedJson(request): ValidatedJson<GiftAnswerRequest>,
) -> Result<StatusCode, ApiError> {
    state
        .gifts
        .answer
        .execute(AnswerGiftCommand {
            actor,
            occasion: request.occasion,
            answer: request.answer,
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/cat/next",
    tag = "gifts",
    security(("bearer_auth" = [])),
    request_body = CatNextRequest,
    responses(
        (status = 200, description = "What the cat says now, at most one bubble, stored as shown before it is sent (another tab gets the next one or `null`). `home`: the late reminder of the nearest calendar occasion, else the nearest early reminder, else the random gift suggestion of the plan due earliest. `date_plan`: only that plan's suggestion; `null` once the plan has started or was cancelled. Reminders follow the caller's gender (spec §7.3) and need a link, notes or a birthday about the partner (O11). Nobody else is told (no WebSocket notice)", body = CatNextResponse),
        (status = 400, description = "`invalid_json`: malformed JSON, wrong type, missing `context` or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: a plan the caller may not see", body = ErrorResponse),
        (status = 422, description = "`context`: `invalid_choice`; `plan_id`: `required` (for `date_plan`), `invalid` (not a UUID), `not_allowed` (with `home`)", body = ErrorResponse),
        (status = 429, description = "`rate_limited`: more than 60 calls in 10 minutes; see `Retry-After`", body = ErrorResponse),
    )
)]
pub async fn next_cat_bubble(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    ValidatedJson(request): ValidatedJson<CatNextRequest>,
) -> Result<Json<CatNextResponse>, ApiError> {
    let bubble = state
        .gifts
        .next_cat_bubble
        .execute(NextCatBubbleCommand {
            actor,
            context: request.context,
            plan_id: request.plan_id,
        })
        .await?;
    Ok(Json(CatNextResponse {
        bubble: bubble.map(Into::into),
    }))
}
