//! HTTP handlers for `/api/v1/wishes`. Thin: extract, delegate, shape the
//! response. The owner is always the user of the access token
//! (`CurrentUser`); someone else's wish answers 404 (P23).

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use crate::modules::auth::presentation::extractors::CurrentUser;
use crate::modules::wishes::application::create_wish::CreateWishCommand;
use crate::modules::wishes::application::delete_wish::DeleteWishCommand;
use crate::modules::wishes::application::list_wishes::ListWishesQuery;
use crate::modules::wishes::application::update_wish::UpdateWishCommand;
use crate::modules::wishes::presentation::dto::{WishRequest, WishResponse, WishesResponse};
use crate::shared::error::{ApiError, ErrorResponse};
use crate::shared::extract::ValidatedJson;
use crate::state::AppState;

/// A wish id from the path. Anything that is not a UUID becomes the nil UUID,
/// which is never a wish id (ids come from `uuidv7()`). The use case then
/// runs as for any unknown id: the body is validated first (422), and the
/// lookup answers 404.
fn wish_id(path: Result<Path<String>, PathRejection>) -> Uuid {
    path.ok()
        .and_then(|Path(raw)| raw.parse().ok())
        .unwrap_or(Uuid::nil())
}

#[utoipa::path(
    get,
    path = "/api/v1/wishes",
    tag = "wishes",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "The signed-in user's own wishes, oldest first", body = WishesResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
    )
)]
pub async fn list_wishes(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
) -> Result<Json<WishesResponse>, ApiError> {
    let wishes = state.wishes.list.execute(ListWishesQuery { actor }).await?;
    Ok(Json(wishes.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/wishes",
    tag = "wishes",
    security(("bearer_auth" = [])),
    request_body = WishRequest,
    responses(
        (status = 201, description = "Wish saved as written, without any analysis", body = WishResponse),
        (status = 400, description = "`invalid_json`: malformed JSON, missing `body` or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 409, description = "`limit_reached`: the user already has 100 wishes", body = ErrorResponse),
        (status = 422, description = "`body`: `required` (blank) or `too_long` (over 200 characters)", body = ErrorResponse),
    )
)]
pub async fn create_wish(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    ValidatedJson(request): ValidatedJson<WishRequest>,
) -> Result<(StatusCode, Json<WishResponse>), ApiError> {
    let wish = state
        .wishes
        .create
        .execute(CreateWishCommand {
            actor,
            body: request.body,
        })
        .await?;
    Ok((StatusCode::CREATED, Json(wish.into())))
}

#[utoipa::path(
    patch,
    path = "/api/v1/wishes/{id}",
    tag = "wishes",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Wish id (UUID)")),
    request_body = WishRequest,
    responses(
        (status = 200, description = "Wish updated", body = WishResponse),
        (status = 400, description = "`invalid_json`", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: no such wish, or it belongs to someone else", body = ErrorResponse),
        (status = 422, description = "`body`: `required` or `too_long`", body = ErrorResponse),
    )
)]
pub async fn update_wish(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<String>, PathRejection>,
    ValidatedJson(request): ValidatedJson<WishRequest>,
) -> Result<Json<WishResponse>, ApiError> {
    let id = wish_id(path);
    let wish = state
        .wishes
        .update
        .execute(UpdateWishCommand {
            actor,
            id,
            body: request.body,
        })
        .await?;
    Ok(Json(wish.into()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/wishes/{id}",
    tag = "wishes",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Wish id (UUID)")),
    responses(
        (status = 204, description = "Wish deleted"),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: no such wish, or it belongs to someone else", body = ErrorResponse),
    )
)]
pub async fn delete_wish(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let id = wish_id(path);
    state
        .wishes
        .delete
        .execute(DeleteWishCommand { actor, id })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
