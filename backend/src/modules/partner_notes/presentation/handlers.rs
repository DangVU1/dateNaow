//! HTTP handlers for `/api/v1/partner-notes`. Thin: extract, delegate, shape
//! the response. The author is always the user of the access token
//! (`CurrentUser`); someone else's note answers 404 (P23).

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use crate::modules::auth::presentation::extractors::CurrentUser;
use crate::modules::partner_notes::application::clear_partner_birthday::ClearPartnerBirthdayCommand;
use crate::modules::partner_notes::application::create_partner_note::CreatePartnerNoteCommand;
use crate::modules::partner_notes::application::delete_partner_note::DeletePartnerNoteCommand;
use crate::modules::partner_notes::application::list_partner_notes::ListPartnerNotesQuery;
use crate::modules::partner_notes::application::update_partner_note::UpdatePartnerNoteCommand;
use crate::modules::partner_notes::presentation::dto::{
    PartnerBirthdayResponse, PartnerNoteRequest, PartnerNoteResponse, PartnerNotesResponse,
    SetPartnerBirthdayRequest,
};
use crate::shared::error::{ApiError, ErrorResponse};
use crate::shared::extract::ValidatedJson;
use crate::state::AppState;

/// A note id from the path. Anything that is not a UUID becomes the nil UUID,
/// which is never a note id (ids come from `uuidv7()`). The use case then
/// runs as for any unknown id: the body is validated first (422), and the
/// lookup answers 404.
fn note_id(path: Result<Path<String>, PathRejection>) -> Uuid {
    path.ok()
        .and_then(|Path(raw)| raw.parse().ok())
        .unwrap_or(Uuid::nil())
}

#[utoipa::path(
    get,
    path = "/api/v1/partner-notes",
    tag = "partner_notes",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "The signed-in user's own notes (oldest first) and partner birthday", body = PartnerNotesResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
    )
)]
pub async fn list_partner_notes(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
) -> Result<Json<PartnerNotesResponse>, ApiError> {
    let overview = state
        .partner_notes
        .list
        .execute(ListPartnerNotesQuery { actor })
        .await?;
    Ok(Json(overview.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/partner-notes",
    tag = "partner_notes",
    security(("bearer_auth" = [])),
    request_body = PartnerNoteRequest,
    responses(
        (status = 201, description = "Note saved", body = PartnerNoteResponse),
        (status = 400, description = "`invalid_json`: malformed JSON, missing `body` or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 409, description = "`limit_reached`: the user already has 100 notes", body = ErrorResponse),
        (status = 422, description = "`body`: `required` (blank) or `too_long` (over 500 characters)", body = ErrorResponse),
    )
)]
pub async fn create_partner_note(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    ValidatedJson(request): ValidatedJson<PartnerNoteRequest>,
) -> Result<(StatusCode, Json<PartnerNoteResponse>), ApiError> {
    let note = state
        .partner_notes
        .create
        .execute(CreatePartnerNoteCommand {
            actor,
            body: request.body,
        })
        .await?;
    Ok((StatusCode::CREATED, Json(note.into())))
}

#[utoipa::path(
    patch,
    path = "/api/v1/partner-notes/{id}",
    tag = "partner_notes",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Note id (UUID)")),
    request_body = PartnerNoteRequest,
    responses(
        (status = 200, description = "Note updated", body = PartnerNoteResponse),
        (status = 400, description = "`invalid_json`", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: no such note, or it belongs to someone else", body = ErrorResponse),
        (status = 422, description = "`body`: `required` or `too_long`", body = ErrorResponse),
    )
)]
pub async fn update_partner_note(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<String>, PathRejection>,
    ValidatedJson(request): ValidatedJson<PartnerNoteRequest>,
) -> Result<Json<PartnerNoteResponse>, ApiError> {
    let id = note_id(path);
    let note = state
        .partner_notes
        .update
        .execute(UpdatePartnerNoteCommand {
            actor,
            id,
            body: request.body,
        })
        .await?;
    Ok(Json(note.into()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/partner-notes/{id}",
    tag = "partner_notes",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Note id (UUID)")),
    responses(
        (status = 204, description = "Note deleted"),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: no such note, or it belongs to someone else", body = ErrorResponse),
    )
)]
pub async fn delete_partner_note(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let id = note_id(path);
    state
        .partner_notes
        .delete
        .execute(DeletePartnerNoteCommand { actor, id })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    put,
    path = "/api/v1/partner-notes/birthday",
    tag = "partner_notes",
    security(("bearer_auth" = [])),
    request_body = SetPartnerBirthdayRequest,
    responses(
        (status = 200, description = "Partner birthday set or replaced", body = PartnerBirthdayResponse),
        (status = 400, description = "`invalid_json`", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 422, description = "`date`: `invalid_date` (e.g. 31 April, or 29 February in a common year); `year`: `year_out_of_range` (before 1900, or a date after today in Vietnam)", body = ErrorResponse),
    )
)]
pub async fn set_partner_birthday(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    ValidatedJson(request): ValidatedJson<SetPartnerBirthdayRequest>,
) -> Result<Json<PartnerBirthdayResponse>, ApiError> {
    let command = request.into_command(actor)?;
    let birthday = state.partner_notes.set_birthday.execute(command).await?;
    Ok(Json(birthday.into()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/partner-notes/birthday",
    tag = "partner_notes",
    security(("bearer_auth" = [])),
    responses(
        (status = 204, description = "Partner birthday removed (also when none was set)"),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
    )
)]
pub async fn clear_partner_birthday(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
) -> Result<StatusCode, ApiError> {
    state
        .partner_notes
        .clear_birthday
        .execute(ClearPartnerBirthdayCommand { actor })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
