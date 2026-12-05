//! HTTP handlers of the date plan API under `/api/v1/date-plans`, and the
//! area list under `/api/v1/areas`. Thin: extract, delegate, shape the
//! response. The user is always the one of the access token
//! (`CurrentUser`), never an id from the client; every permission is checked
//! by the use cases (P31).

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use crate::modules::auth::presentation::extractors::CurrentUser;
use crate::modules::date_plans::application::add_item::AddItemCommand;
use crate::modules::date_plans::application::area_names;
use crate::modules::date_plans::application::cancel_plan::CancelPlanCommand;
use crate::modules::date_plans::application::confirm_surprise::ConfirmSurpriseCommand;
use crate::modules::date_plans::application::create_plan::CreatePlanCommand;
use crate::modules::date_plans::application::get_plan::GetPlanQuery;
use crate::modules::date_plans::application::get_suggestions::GetSuggestionsQuery;
use crate::modules::date_plans::application::list_plans::ListPlansQuery;
use crate::modules::date_plans::application::propose_pick::ProposePickCommand;
use crate::modules::date_plans::application::respond_pick::RespondPickCommand;
use crate::modules::date_plans::application::set_gift_budget::SetGiftBudgetCommand;
use crate::modules::date_plans::application::set_location::SetLocationCommand;
use crate::modules::date_plans::application::update_plan::UpdatePlanCommand;
use crate::modules::date_plans::application::withdraw_pick::WithdrawPickCommand;
use crate::modules::date_plans::presentation::dto::{
    AddItemRequest, ChatItemResponse, ConfirmPlaceRequest, CreatePlanRequest, GiftBudgetRequest,
    GiftBudgetResponse, ListPlansParams, LocationRequest, PendingPickResponse, PlanDetailResponse,
    PlanListResponse, ProposePickRequest, RespondPickRequest, SuggestionsResponse,
    UpdatePlanRequest,
};
use crate::shared::error::{ApiError, ErrorResponse, FieldErrors};
use crate::shared::extract::{QueryParams, ValidatedJson};
use crate::state::AppState;

/// A plan id from the path. Anything that is not a UUID becomes the nil
/// UUID, which is never an id (ids come from `uuidv7()`), so it answers 404
/// like any unknown id; a body is still validated first.
pub(super) fn plan_id(path: Result<Path<String>, PathRejection>) -> Uuid {
    path.ok()
        .and_then(|Path(raw)| raw.parse().ok())
        .unwrap_or(Uuid::nil())
}

/// A plan id and a pick id from the path, each read like `plan_id`: an id
/// that is not a UUID becomes the nil UUID, which matches no plan or pick.
fn plan_and_pick_ids(path: Result<Path<(String, String)>, PathRejection>) -> (Uuid, Uuid) {
    let parse = |raw: &str| raw.parse().unwrap_or(Uuid::nil());
    path.ok()
        .map(|Path((plan, pick))| (parse(&plan), parse(&pick)))
        .unwrap_or((Uuid::nil(), Uuid::nil()))
}

#[utoipa::path(
    post,
    path = "/api/v1/date-plans",
    tag = "date-plans",
    security(("bearer_auth" = [])),
    request_body = CreatePlanRequest,
    responses(
        (status = 201, description = "The new plan as its creator sees it", body = PlanDetailResponse),
        (status = 400, description = "`invalid_json`: malformed JSON or time, wrong type, missing or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 409, description = "`not_linked`: a together plan needs a couple", body = ErrorResponse),
        (status = 422, description = "`mode`: `invalid_choice`; `starts_at`, `outing_budget_vnd`, `gift_budget_vnd`: `out_of_range`; `partner_area`: `invalid_choice` or `not_allowed`", body = ErrorResponse),
    )
)]
pub async fn create_plan(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    ValidatedJson(request): ValidatedJson<CreatePlanRequest>,
) -> Result<(StatusCode, Json<PlanDetailResponse>), ApiError> {
    let plan = state
        .date_plans
        .create
        .execute(CreatePlanCommand {
            actor,
            mode: request.mode,
            starts_at: request.starts_at,
            outing_budget_vnd: request.outing_budget_vnd,
            gift_budget_vnd: request.gift_budget_vnd,
            partner_area: request.partner_area,
        })
        .await?;
    Ok((StatusCode::CREATED, Json(plan.into())))
}

#[utoipa::path(
    get,
    path = "/api/v1/date-plans",
    tag = "date-plans",
    security(("bearer_auth" = [])),
    params(ListPlansParams),
    responses(
        (status = 200, description = "One page of the plans the caller may see: together plans of the couple (also after unlinking, as history) and the caller's own surprise plans", body = PlanListResponse),
        (status = 400, description = "`invalid_query`: the query string cannot be read (e.g. a repeated parameter)", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 422, description = "`scope`: `invalid_choice`; `page`, `per_page`: `invalid` or `out_of_range`", body = ErrorResponse),
    )
)]
pub async fn list_plans(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    QueryParams(params): QueryParams<ListPlansParams>,
) -> Result<Json<PlanListResponse>, ApiError> {
    let paged = state
        .date_plans
        .list
        .execute(ListPlansQuery {
            actor,
            scope: params.scope,
            page: params.page,
            per_page: params.per_page,
        })
        .await?;
    Ok(Json(paged.into()))
}

#[utoipa::path(
    get,
    path = "/api/v1/date-plans/{id}",
    tag = "date-plans",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Plan id (UUID)")),
    responses(
        (status = 200, description = "The plan as the caller sees it: own gift budget only, location flags only", body = PlanDetailResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: no such plan, or the caller may not see it", body = ErrorResponse),
    )
)]
pub async fn get_plan(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<String>, PathRejection>,
) -> Result<Json<PlanDetailResponse>, ApiError> {
    let plan = state
        .date_plans
        .get
        .execute(GetPlanQuery {
            actor,
            plan_id: plan_id(path),
        })
        .await?;
    Ok(Json(plan.into()))
}

#[utoipa::path(
    patch,
    path = "/api/v1/date-plans/{id}",
    tag = "date-plans",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Plan id (UUID)")),
    request_body = UpdatePlanRequest,
    responses(
        (status = 200, description = "The plan after the change. On a together plan a change of time or budget adds a system line by the caller. A change counts against the chat limit; a PATCH that changes nothing does not", body = PlanDetailResponse),
        (status = 400, description = "`invalid_json`: malformed JSON or time, wrong type or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: no such plan, or the caller may not see it", body = ErrorResponse),
        (status = 409, description = "`plan_closed`: started or cancelled; `wrong_mode`: `partner_area` on a together plan", body = ErrorResponse),
        (status = 422, description = "`starts_at`, `outing_budget_vnd`: `out_of_range`; `partner_area`: `invalid_choice`", body = ErrorResponse),
        (status = 429, description = "`rate_limited` (60 chat writes and plan changes per 10 minutes), with `Retry-After` in seconds", body = ErrorResponse),
    )
)]
pub async fn update_plan(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<String>, PathRejection>,
    ValidatedJson(request): ValidatedJson<UpdatePlanRequest>,
) -> Result<Json<PlanDetailResponse>, ApiError> {
    let plan = state
        .date_plans
        .update
        .execute(UpdatePlanCommand {
            actor,
            plan_id: plan_id(path),
            starts_at: request.starts_at,
            outing_budget_vnd: request.outing_budget_vnd,
            partner_area: request.partner_area,
        })
        .await?;
    Ok(Json(plan.into()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/date-plans/{id}",
    tag = "date-plans",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Plan id (UUID)")),
    responses(
        (status = 204, description = "Cancelled (kept as history with `cancel_reason: by_user`); its pending pick is cancelled and the locations are deleted. Already cancelled: also 204"),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: no such plan, or the caller may not see it", body = ErrorResponse),
        (status = 409, description = "`plan_closed`: the plan has started", body = ErrorResponse),
    )
)]
pub async fn cancel_plan(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    state
        .date_plans
        .cancel
        .execute(CancelPlanCommand {
            actor,
            plan_id: plan_id(path),
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    put,
    path = "/api/v1/date-plans/{id}/my-gift-budget",
    tag = "date-plans",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Plan id (UUID)")),
    request_body = GiftBudgetRequest,
    responses(
        (status = 200, description = "The caller's own gift budget for the plan, as stored (`null`: deleted). Nobody else ever sees it", body = GiftBudgetResponse),
        (status = 400, description = "`invalid_json`: malformed JSON, wrong type or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: no such plan, or the caller may not see it", body = ErrorResponse),
        (status = 409, description = "`plan_closed`: started or cancelled", body = ErrorResponse),
        (status = 422, description = "`amount_vnd`: `required` when missing, `out_of_range` outside 0 - 100 000 000", body = ErrorResponse),
    )
)]
pub async fn set_gift_budget(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<String>, PathRejection>,
    ValidatedJson(request): ValidatedJson<GiftBudgetRequest>,
) -> Result<Json<GiftBudgetResponse>, ApiError> {
    let Some(amount_vnd) = request.amount_vnd else {
        let mut fields = FieldErrors::new();
        fields.insert("amount_vnd".to_owned(), vec!["required".to_owned()]);
        return Err(ApiError::Validation(fields));
    };
    let stored = state
        .date_plans
        .set_gift_budget
        .execute(SetGiftBudgetCommand {
            actor,
            plan_id: plan_id(path),
            amount_vnd,
        })
        .await?;
    Ok(Json(GiftBudgetResponse { amount_vnd: stored }))
}

#[utoipa::path(
    put,
    path = "/api/v1/date-plans/{id}/my-location",
    tag = "date-plans",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Plan id (UUID)")),
    request_body = LocationRequest,
    responses(
        (status = 204, description = "Stored as the caller's one location for this plan, replacing the previous one: coordinates rounded to two decimals, or the area's centre. Used only to suggest places; the partner only sees `partner_location_set`"),
        (status = 400, description = "`invalid_json`: malformed JSON, wrong type or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: no such plan, or the caller may not see it", body = ErrorResponse),
        (status = 409, description = "`plan_closed`: started or cancelled", body = ErrorResponse),
        (status = 422, description = "`location`: `exactly_one` (give `lat` and `lng`, or `area`); `lat`, `lng`: `required` or `out_of_range`; `area`: `invalid_choice`", body = ErrorResponse),
        (status = 429, description = "`rate_limited` (10 updates per hour per plan), with `Retry-After` in seconds", body = ErrorResponse),
    )
)]
pub async fn set_location(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<String>, PathRejection>,
    ValidatedJson(request): ValidatedJson<LocationRequest>,
) -> Result<StatusCode, ApiError> {
    state
        .date_plans
        .set_location
        .execute(SetLocationCommand {
            actor,
            plan_id: plan_id(path),
            lat: request.lat,
            lng: request.lng,
            area: request.area,
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/date-plans/{id}/suggestions",
    tag = "date-plans",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Plan id (UUID)")),
    responses(
        (status = 200, description = "Up to 10 visible places, best first, ranked around the caller's location (and the partner's, or the partner's area on a surprise plan) with the caller's own notes about the partner. No score, distance or coordinates", body = SuggestionsResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: no such plan, or the caller may not see it", body = ErrorResponse),
        (status = 409, description = "`plan_closed`: started or cancelled; `location_required`: the caller has not shared a location for this plan", body = ErrorResponse),
        (status = 429, description = "`rate_limited` (30 per 10 minutes per person), with `Retry-After` in seconds", body = ErrorResponse),
    )
)]
pub async fn get_suggestions(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<String>, PathRejection>,
) -> Result<Json<SuggestionsResponse>, ApiError> {
    let places = state
        .date_plans
        .get_suggestions
        .execute(GetSuggestionsQuery {
            actor,
            plan_id: plan_id(path),
        })
        .await?;
    Ok(Json(places.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/date-plans/{id}/items",
    tag = "date-plans",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Plan id (UUID)")),
    request_body = AddItemRequest,
    responses(
        (status = 201, description = "The new chat line, by `me`", body = ChatItemResponse),
        (status = 400, description = "`invalid_json`: malformed JSON or UUID, wrong type or unknown field (there is no free-text field)", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: no such plan, or the caller may not see it", body = ErrorResponse),
        (status = 409, description = "`plan_closed`: started or cancelled; `wrong_mode`: a surprise plan has no chat; `place_unavailable`: the catalogue place is hidden or unknown; `limit_reached`: the plan holds 300 lines", body = ErrorResponse),
        (status = 422, description = "`content`: `exactly_one` (give one of `place_id`, `custom_name` + `custom_address`, `quick_code`); `custom_name`, `custom_address`: `required` or `too_long`; `quick_code`: `invalid`. Counted against the chat limit (a malformed 400 body is not)", body = ErrorResponse),
        (status = 429, description = "`rate_limited` (60 chat writes and plan changes per 10 minutes), with `Retry-After` in seconds", body = ErrorResponse),
    )
)]
pub async fn add_item(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<String>, PathRejection>,
    ValidatedJson(request): ValidatedJson<AddItemRequest>,
) -> Result<(StatusCode, Json<ChatItemResponse>), ApiError> {
    let item = state
        .date_plans
        .add_item
        .execute(AddItemCommand {
            actor,
            plan_id: plan_id(path),
            place_id: request.place_id,
            custom_name: request.custom_name,
            custom_address: request.custom_address,
            quick_code: request.quick_code,
        })
        .await?;
    Ok((StatusCode::CREATED, Json(item.into())))
}

#[utoipa::path(
    post,
    path = "/api/v1/date-plans/{id}/picks",
    tag = "date-plans",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Plan id (UUID)")),
    request_body = ProposePickRequest,
    responses(
        (status = 201, description = "The new pending pick, proposed by `me`; the partner answers it", body = PendingPickResponse),
        (status = 400, description = "`invalid_json`: malformed JSON or UUID, wrong type, missing or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: no such plan, or the caller may not see it", body = ErrorResponse),
        (status = 409, description = "`plan_closed`: started or cancelled; `wrong_mode`: a surprise plan has no chat; `pick_pending`: a pick already waits for an answer; `place_unavailable`: the card's place is hidden", body = ErrorResponse),
        (status = 422, description = "`item_id`: `invalid`: not a place card of this plan. Counted against the chat limit (a malformed 400 body is not)", body = ErrorResponse),
        (status = 429, description = "`rate_limited` (60 chat writes and plan changes per 10 minutes), with `Retry-After` in seconds", body = ErrorResponse),
    )
)]
pub async fn propose_pick(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<String>, PathRejection>,
    ValidatedJson(request): ValidatedJson<ProposePickRequest>,
) -> Result<(StatusCode, Json<PendingPickResponse>), ApiError> {
    let pick = state
        .date_plans
        .propose_pick
        .execute(ProposePickCommand {
            actor,
            plan_id: plan_id(path),
            item_id: request.item_id,
        })
        .await?;
    Ok((StatusCode::CREATED, Json(pick.into())))
}

#[utoipa::path(
    post,
    path = "/api/v1/date-plans/{id}/picks/{pick_id}/respond",
    tag = "date-plans",
    security(("bearer_auth" = [])),
    params(
        ("id" = String, Path, description = "Plan id (UUID)"),
        ("pick_id" = String, Path, description = "Pick id (UUID)"),
    ),
    request_body = RespondPickRequest,
    responses(
        (status = 200, description = "The plan after the answer: accepting confirms the card (`confirmed_item_id`) with a `confirmed` line, declining adds a `pick_declined` line and keeps an earlier place; the line is by the caller. Not counted against the chat limit", body = PlanDetailResponse),
        (status = 400, description = "`invalid_json`: malformed JSON, wrong type, missing or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`not_your_turn`: the proposer cannot answer their own pick", body = ErrorResponse),
        (status = 404, description = "`not_found`: no such plan, the caller may not see it, or the pick is not pending in this plan", body = ErrorResponse),
        (status = 409, description = "`plan_closed`: started or cancelled; `wrong_mode`: a surprise plan has no picks; `place_unavailable`: accepting a card whose place was hidden (the pick stays pending)", body = ErrorResponse),
    )
)]
pub async fn respond_pick(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<(String, String)>, PathRejection>,
    ValidatedJson(request): ValidatedJson<RespondPickRequest>,
) -> Result<Json<PlanDetailResponse>, ApiError> {
    let (plan_id, pick_id) = plan_and_pick_ids(path);
    let plan = state
        .date_plans
        .respond_pick
        .execute(RespondPickCommand {
            actor,
            plan_id,
            pick_id,
            accept: request.accept,
        })
        .await?;
    Ok(Json(plan.into()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/date-plans/{id}/picks/{pick_id}",
    tag = "date-plans",
    security(("bearer_auth" = [])),
    params(
        ("id" = String, Path, description = "Plan id (UUID)"),
        ("pick_id" = String, Path, description = "Pick id (UUID)"),
    ),
    responses(
        (status = 204, description = "Withdrawn, with a `pick_withdrawn` line by the caller. A pick that is not pending in this plan any more: also 204, nothing changes. Not counted against the chat limit"),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`not_your_turn`: only the proposer withdraws a pending pick", body = ErrorResponse),
        (status = 404, description = "`not_found`: no such plan, or the caller may not see it", body = ErrorResponse),
        (status = 409, description = "`plan_closed`: started or cancelled; `wrong_mode`: a surprise plan has no picks", body = ErrorResponse),
    )
)]
pub async fn withdraw_pick(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<(String, String)>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let (plan_id, pick_id) = plan_and_pick_ids(path);
    state
        .date_plans
        .withdraw_pick
        .execute(WithdrawPickCommand {
            actor,
            plan_id,
            pick_id,
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/v1/date-plans/{id}/confirm",
    tag = "date-plans",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Plan id (UUID)")),
    request_body = ConfirmPlaceRequest,
    responses(
        (status = 200, description = "Surprise plans only: the place is added as a line and becomes `confirmed_item_id` (choosing again replaces it)", body = PlanDetailResponse),
        (status = 400, description = "`invalid_json`: malformed JSON or UUID, wrong type or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: no such plan, or the caller may not see it", body = ErrorResponse),
        (status = 409, description = "`plan_closed`: started or cancelled; `wrong_mode`: a together plan's place is chosen in the chat; `place_unavailable`: the catalogue place is hidden or unknown; `limit_reached`: the plan holds 300 lines", body = ErrorResponse),
        (status = 422, description = "`content`: `exactly_one` (give `place_id` or `custom_name` + `custom_address`); `custom_name`, `custom_address`: `required` or `too_long`. Counted against the chat limit (a malformed 400 body is not)", body = ErrorResponse),
        (status = 429, description = "`rate_limited` (60 chat writes and plan changes per 10 minutes), with `Retry-After` in seconds", body = ErrorResponse),
    )
)]
pub async fn confirm_place(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<String>, PathRejection>,
    ValidatedJson(request): ValidatedJson<ConfirmPlaceRequest>,
) -> Result<Json<PlanDetailResponse>, ApiError> {
    let plan = state
        .date_plans
        .confirm_surprise
        .execute(ConfirmSurpriseCommand {
            actor,
            plan_id: plan_id(path),
            place_id: request.place_id,
            custom_name: request.custom_name,
            custom_address: request.custom_address,
        })
        .await?;
    Ok(Json(plan.into()))
}

#[utoipa::path(
    get,
    path = "/api/v1/areas",
    tag = "date-plans",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "The \"Chọn quận\" list in display order: names only, no coordinates", body = Vec<String>, example = json!(["Quận 1", "Quận 3"])),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
    )
)]
pub async fn list_areas(CurrentUser(_actor): CurrentUser) -> Json<Vec<&'static str>> {
    Json(area_names())
}
