//! HTTP handlers of the place API: search for signed-in users under
//! `/api/v1/places`, and the admin catalogue under `/api/v1/admin/places`.
//! Thin: `AdminActor` re-reads the role from the database (401 without a
//! valid token, 403 for a non-admin), and every admin use case checks it
//! again (P29).

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use crate::modules::admin::presentation::extractors::AdminActor;
use crate::modules::auth::presentation::extractors::CurrentUser;
use crate::modules::places::application::create_place::CreatePlaceCommand;
use crate::modules::places::application::get_place_admin::GetPlaceAdminQuery;
use crate::modules::places::application::list_places_admin::ListPlacesAdminQuery;
use crate::modules::places::application::search_places::SearchPlacesQuery;
use crate::modules::places::application::set_place_hidden::SetPlaceHiddenCommand;
use crate::modules::places::application::update_place::UpdatePlaceCommand;
use crate::modules::places::presentation::dto::{
    AdminPlaceListResponse, AdminPlaceResponse, AdminPlacesParams, PlaceCardListResponse,
    PlaceRequest, SearchPlacesParams,
};
use crate::shared::actor::Actor;
use crate::shared::error::{ApiError, ErrorResponse};
use crate::shared::extract::{QueryParams, ValidatedJson};
use crate::state::AppState;

/// A place id from the path. Anything that is not a UUID becomes the nil
/// UUID, which is never an id (ids come from `uuidv7()`), so it answers 404
/// like any unknown id; a PATCH body is still validated first.
fn place_id(path: Result<Path<String>, PathRejection>) -> Uuid {
    path.ok()
        .and_then(|Path(raw)| raw.parse().ok())
        .unwrap_or(Uuid::nil())
}

#[utoipa::path(
    get,
    path = "/api/v1/places",
    tag = "places",
    security(("bearer_auth" = [])),
    params(SearchPlacesParams),
    responses(
        (status = 200, description = "One page of visible places, ordered by name. Cards carry no coordinates", body = PlaceCardListResponse),
        (status = 400, description = "`invalid_query`: the query string cannot be read (e.g. a repeated parameter)", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 422, description = "`q`: `invalid` (only punctuation) or `too_long`; `district`: `too_long`; `page`, `per_page`: `invalid` or `out_of_range`", body = ErrorResponse),
    )
)]
pub async fn search_places(
    State(state): State<AppState>,
    CurrentUser(_actor): CurrentUser,
    QueryParams(params): QueryParams<SearchPlacesParams>,
) -> Result<Json<PlaceCardListResponse>, ApiError> {
    let paged = state
        .places
        .search
        .execute(SearchPlacesQuery {
            q: params.q,
            district: params.district,
            page: params.page,
            per_page: params.per_page,
        })
        .await?;
    Ok(Json(paged.into()))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/places",
    tag = "admin",
    security(("bearer_auth" = [])),
    params(AdminPlacesParams),
    responses(
        (status = 200, description = "One page of the catalogue, hidden places included, ordered by name", body = AdminPlaceListResponse),
        (status = 400, description = "`invalid_query`", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`: the account is not an admin", body = ErrorResponse),
        (status = 422, description = "`q`: `invalid` or `too_long`; `hidden`: `invalid_choice`; `page`, `per_page`: `invalid` or `out_of_range`", body = ErrorResponse),
    )
)]
pub async fn list_places(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    QueryParams(params): QueryParams<AdminPlacesParams>,
) -> Result<Json<AdminPlaceListResponse>, ApiError> {
    let paged = state
        .admin_places
        .list
        .execute(ListPlacesAdminQuery {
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
    path = "/api/v1/admin/places",
    tag = "admin",
    security(("bearer_auth" = [])),
    request_body = PlaceRequest,
    responses(
        (status = 201, description = "Place added, visible and without a photo", body = AdminPlaceResponse),
        (status = 400, description = "`invalid_json`: malformed JSON, wrong type or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
        (status = 422, description = "Per field: `name`, `address`, `district` (`required`, `too_long`); `lat`, `lng` (`required`, `out_of_range`); `price_min_vnd` (`required`, `out_of_range`, `min_above_max`); `price_max_vnd` (`required`, `out_of_range`); `rating` (`required`, `out_of_range`: outside 1.0-5.0 or not on a 0.1 step); `category` (`required`, `invalid_choice`); `tags` (`too_many_tags`, `invalid_tag`); `opening_hours` (`invalid_hours`: weekday outside 0-6, time not `HH:MM`, equal times or more than two ranges a day; `overlapping_hours`)", body = ErrorResponse),
    )
)]
pub async fn create_place(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    ValidatedJson(request): ValidatedJson<PlaceRequest>,
) -> Result<(StatusCode, Json<AdminPlaceResponse>), ApiError> {
    let place = state
        .admin_places
        .create
        .execute(CreatePlaceCommand {
            actor,
            input: request.into(),
        })
        .await?;
    Ok((StatusCode::CREATED, Json(place.into())))
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/places/{id}",
    tag = "admin",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Place id (UUID)")),
    responses(
        (status = 200, description = "The place, hidden or not", body = AdminPlaceResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
        (status = 404, description = "`not_found`", body = ErrorResponse),
    )
)]
pub async fn get_place(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    path: Result<Path<String>, PathRejection>,
) -> Result<Json<AdminPlaceResponse>, ApiError> {
    let place = state
        .admin_places
        .get
        .execute(GetPlaceAdminQuery {
            actor,
            id: place_id(path),
        })
        .await?;
    Ok(Json(place.into()))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/places/{id}",
    tag = "admin",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Place id (UUID)")),
    request_body = PlaceRequest,
    responses(
        (status = 200, description = "Place replaced: every field and the opening hours, in one transaction. The photo and the hidden state stay", body = AdminPlaceResponse),
        (status = 400, description = "`invalid_json`", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
        (status = 404, description = "`not_found`", body = ErrorResponse),
        (status = 422, description = "Same field codes as `POST`", body = ErrorResponse),
    )
)]
pub async fn update_place(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    path: Result<Path<String>, PathRejection>,
    ValidatedJson(request): ValidatedJson<PlaceRequest>,
) -> Result<Json<AdminPlaceResponse>, ApiError> {
    let place = state
        .admin_places
        .update
        .execute(UpdatePlaceCommand {
            actor,
            id: place_id(path),
            input: request.into(),
        })
        .await?;
    Ok(Json(place.into()))
}

async fn set_hidden(
    state: &AppState,
    actor: Actor,
    path: Result<Path<String>, PathRejection>,
    hidden: bool,
) -> Result<Json<AdminPlaceResponse>, ApiError> {
    let place = state
        .admin_places
        .set_hidden
        .execute(SetPlaceHiddenCommand {
            actor,
            id: place_id(path),
            hidden,
        })
        .await?;
    Ok(Json(place.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/places/{id}/hide",
    tag = "admin",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Place id (UUID)")),
    responses(
        (status = 200, description = "Place hidden: no longer recommended or found by users; chat cards still show it, dimmed. Hiding a hidden place changes nothing", body = AdminPlaceResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
        (status = 404, description = "`not_found`", body = ErrorResponse),
    )
)]
pub async fn hide_place(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    path: Result<Path<String>, PathRejection>,
) -> Result<Json<AdminPlaceResponse>, ApiError> {
    set_hidden(&state, actor, path, true).await
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/places/{id}/unhide",
    tag = "admin",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Place id (UUID)")),
    responses(
        (status = 200, description = "Place visible again. Showing a visible place changes nothing", body = AdminPlaceResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
        (status = 404, description = "`not_found`", body = ErrorResponse),
    )
)]
pub async fn unhide_place(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    path: Result<Path<String>, PathRejection>,
) -> Result<Json<AdminPlaceResponse>, ApiError> {
    set_hidden(&state, actor, path, false).await
}
