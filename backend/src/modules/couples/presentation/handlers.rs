//! HTTP handlers for `/api/v1/couple` and `/api/v1/note-prompts`. Thin:
//! extract, delegate, shape the response. The user is always the one of the
//! access token (`CurrentUser`), never an id from the client.

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;

use crate::modules::auth::presentation::extractors::CurrentUser;
use crate::modules::couples::application::answer_note_prompt::AnswerNotePromptCommand;
use crate::modules::couples::application::create_invite::CreateInviteCommand;
use crate::modules::couples::application::get_my_couple::GetMyCoupleQuery;
use crate::modules::couples::application::list_note_prompts::ListNotePromptsQuery;
use crate::modules::couples::application::redeem_invite::RedeemInviteCommand;
use crate::modules::couples::application::unlink::UnlinkCommand;
use crate::modules::couples::domain::NotePromptKind;
use crate::modules::couples::presentation::dto::{
    AnswerNotePromptRequest, CoupleResponse, InviteResponse, NotePromptsResponse, RedeemRequest,
    SetPartnerNicknameRequest, UpdateCoupleRequest,
};
use crate::shared::client_ip::ClientIp;
use crate::shared::error::{ApiError, ErrorResponse};
use crate::shared::extract::ValidatedJson;
use crate::state::AppState;

#[utoipa::path(
    get,
    path = "/api/v1/couple",
    tag = "couples",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "`single` with the open invite (or `null`), or `linked` with the partner's email, the link date and the anniversary", body = CoupleResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
    )
)]
pub async fn get_my_couple(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
) -> Result<Json<CoupleResponse>, ApiError> {
    let status = state
        .couples
        .get_my_couple
        .execute(GetMyCoupleQuery { actor })
        .await?;
    Ok(Json(CoupleResponse::new(
        status,
        &state.config.app_base_url,
    )))
}

#[utoipa::path(
    post,
    path = "/api/v1/couple/invites",
    tag = "couples",
    security(("bearer_auth" = [])),
    responses(
        (status = 201, description = "A new code, valid 24 hours; any earlier open code stops working", body = InviteResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 409, description = "`already_linked`: the user is in a couple", body = ErrorResponse),
    )
)]
pub async fn create_invite(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
) -> Result<(StatusCode, Json<InviteResponse>), ApiError> {
    let invite = state
        .couples
        .create_invite
        .execute(CreateInviteCommand { actor })
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(InviteResponse::new(invite, &state.config.app_base_url)),
    ))
}

#[utoipa::path(
    post,
    path = "/api/v1/couple/redeem",
    tag = "couples",
    security(("bearer_auth" = [])),
    request_body = RedeemRequest,
    responses(
        (status = 201, description = "Linked; same shape as `GET /api/v1/couple` with `status: linked`", body = CoupleResponse),
        (status = 400, description = "`invalid_json`: malformed JSON, missing `code` or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 409, description = "`already_linked`: the user is in a couple", body = ErrorResponse),
        (status = 422, description = "`code`: `invalid_format` (not a code, or over 64 characters), `invalid_or_expired` (unknown, used, revoked or expired code, or its creator is linked) or `own_code`", body = ErrorResponse),
        (status = 429, description = "`rate_limited` (an hour: 10 per account, 30 per IP; every attempt counts), with `Retry-After` in seconds", body = ErrorResponse),
    )
)]
pub async fn redeem_invite(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    ClientIp(client_ip): ClientIp,
    ValidatedJson(request): ValidatedJson<RedeemRequest>,
) -> Result<(StatusCode, Json<CoupleResponse>), ApiError> {
    let view = state
        .couples
        .redeem
        .execute(RedeemInviteCommand {
            actor,
            code: request.code,
            client_ip,
        })
        .await?;
    Ok((StatusCode::CREATED, Json(view.into())))
}

#[utoipa::path(
    patch,
    path = "/api/v1/couple",
    tag = "couples",
    security(("bearer_auth" = [])),
    request_body = UpdateCoupleRequest,
    responses(
        (status = 200, description = "Anniversary set (or cleared with `null`); either partner may change it", body = CoupleResponse),
        (status = 400, description = "`invalid_json`: malformed JSON or date, wrong type or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: the user is not in a couple", body = ErrorResponse),
        (status = 422, description = "`anniversary_on`: `required` when missing, `out_of_range` when after today (Vietnam time) or before 1950-01-01", body = ErrorResponse),
    )
)]
pub async fn update_couple(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    ValidatedJson(request): ValidatedJson<UpdateCoupleRequest>,
) -> Result<Json<CoupleResponse>, ApiError> {
    let command = request.into_command(actor)?;
    let view = state.couples.update_anniversary.execute(command).await?;
    Ok(Json(view.into()))
}

#[utoipa::path(
    put,
    path = "/api/v1/couple/partner-nickname",
    tag = "couples",
    security(("bearer_auth" = [])),
    request_body = SetPartnerNicknameRequest,
    responses(
        (status = 200, description = "The caller's own nickname for the partner set (or cleared with `null`, `\"\"` or blanks); same shape as `GET /api/v1/couple` with `status: linked`. Only the caller ever sees it", body = CoupleResponse),
        (status = 400, description = "`invalid_json`: malformed JSON, non-string `nickname` or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: the user is not in a couple", body = ErrorResponse),
        (status = 422, description = "`nickname`: `required` when missing, `too_long` when over 30 characters after cleaning", body = ErrorResponse),
    )
)]
pub async fn set_partner_nickname(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    ValidatedJson(request): ValidatedJson<SetPartnerNicknameRequest>,
) -> Result<Json<CoupleResponse>, ApiError> {
    let command = request.into_command(actor)?;
    let view = state.couples.set_partner_nickname.execute(command).await?;
    Ok(Json(view.into()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/couple",
    tag = "couples",
    security(("bearer_auth" = [])),
    responses(
        (status = 204, description = "Unlinked for both partners"),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: the user is not in a couple", body = ErrorResponse),
    )
)]
pub async fn unlink(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
) -> Result<StatusCode, ApiError> {
    state
        .couples
        .unlink
        .execute(UnlinkCommand { actor })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/note-prompts",
    tag = "couples",
    security(("bearer_auth" = [])),
    responses(
        (status = 200, description = "The user's pending note questions, `refresh` first; `[]` when none", body = NotePromptsResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
    )
)]
pub async fn list_note_prompts(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
) -> Result<Json<NotePromptsResponse>, ApiError> {
    let prompts = state
        .couples
        .list_note_prompts
        .execute(ListNotePromptsQuery { actor })
        .await?;
    Ok(Json(prompts.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/note-prompts/{kind}/answer",
    tag = "couples",
    security(("bearer_auth" = [])),
    params(("kind" = String, Path, description = "`refresh` or `update`")),
    request_body = AnswerNotePromptRequest,
    responses(
        (status = 204, description = "Answered. `refresh` with `accept: true` permanently deleted the user's own partner notes, partner birthday and wishes; every other answer only removed the question"),
        (status = 400, description = "`invalid_json`: malformed JSON, missing or non-boolean `accept`, or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 404, description = "`not_found`: unknown `kind`, or no such question is pending (nothing is deleted)", body = ErrorResponse),
    )
)]
pub async fn answer_note_prompt(
    State(state): State<AppState>,
    CurrentUser(actor): CurrentUser,
    path: Result<Path<String>, PathRejection>,
    body: Result<ValidatedJson<AnswerNotePromptRequest>, ApiError>,
) -> Result<StatusCode, ApiError> {
    // An unknown kind is 404 like an unknown route, whatever the body; only
    // then is a body rejection (400) surfaced.
    let kind = path
        .ok()
        .and_then(|Path(raw)| raw.parse::<NotePromptKind>().ok())
        .ok_or(ApiError::NotFound)?;
    let ValidatedJson(request) = body?;
    state
        .couples
        .answer_note_prompt
        .execute(AnswerNotePromptCommand {
            actor,
            kind,
            accept: request.accept,
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
