//! HTTP handlers of the admin dictionary API under `/api/v1/admin`. Thin:
//! `AdminActor` re-reads the role from the database (401 without a valid
//! token, 403 for a non-admin), and every use case checks it again (P29).

use axum::Json;
use axum::extract::rejection::PathRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use crate::modules::admin::presentation::extractors::AdminActor;
use crate::modules::text_analysis::application::create_keyword::CreateKeywordCommand;
use crate::modules::text_analysis::application::delete_keyword::DeleteKeywordCommand;
use crate::modules::text_analysis::application::dismiss_unrecognized::DismissUnrecognizedCommand;
use crate::modules::text_analysis::application::list_keywords::ListKeywordsQuery;
use crate::modules::text_analysis::application::list_unrecognized::ListUnrecognizedQuery;
use crate::modules::text_analysis::application::update_keyword::UpdateKeywordCommand;
use crate::modules::text_analysis::presentation::dto::{
    KeywordListResponse, KeywordRequest, KeywordResponse, ListKeywordsParams, PageParams,
    UnrecognizedKeywordListResponse,
};
use crate::shared::error::{ApiError, ErrorResponse};
use crate::shared::extract::{QueryParams, ValidatedJson};
use crate::state::AppState;

/// An id from the path. Anything that is not a UUID becomes the nil UUID,
/// which is never an id (ids come from `uuidv7()`), so it answers 404 like
/// any unknown id; a PATCH body is still validated first.
fn path_id(path: Result<Path<String>, PathRejection>) -> Uuid {
    path.ok()
        .and_then(|Path(raw)| raw.parse().ok())
        .unwrap_or(Uuid::nil())
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/keywords",
    tag = "admin",
    security(("bearer_auth" = [])),
    params(ListKeywordsParams),
    responses(
        (status = 200, description = "One page of the keyword dictionary, ordered by phrase", body = KeywordListResponse),
        (status = 400, description = "`invalid_query`: the query string cannot be read (e.g. a repeated parameter)", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`: the account is not an admin", body = ErrorResponse),
        (status = 422, description = "`kind`: `invalid_choice`; `q`: `too_long`; `page`, `per_page`: `invalid` or `out_of_range`", body = ErrorResponse),
    )
)]
pub async fn list_keywords(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    QueryParams(params): QueryParams<ListKeywordsParams>,
) -> Result<Json<KeywordListResponse>, ApiError> {
    let paged = state
        .admin_keywords
        .list_keywords
        .execute(ListKeywordsQuery {
            actor,
            kind: params.kind,
            q: params.q,
            page: params.page,
            per_page: params.per_page,
        })
        .await?;
    Ok(Json(paged.into()))
}

#[utoipa::path(
    post,
    path = "/api/v1/admin/keywords",
    tag = "admin",
    security(("bearer_auth" = [])),
    request_body = KeywordRequest,
    responses(
        (status = 201, description = "Keyword added; the next analysis uses it, and the phrase leaves the unrecognised list", body = KeywordResponse),
        (status = 400, description = "`invalid_json`: malformed JSON, wrong type or unknown field", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
        (status = 409, description = "`keyword_exists`: same kind and phrase", body = ErrorResponse),
        (status = 422, description = "Per field: `kind` (`required`, `invalid_choice`), `phrase` (`required`, `too_long`, `too_many_words`, `has_digits`), `gift_name` (`required`, `not_allowed`, `too_long`, `invalid`), `tags` (`not_allowed`, `too_many` or a phrase code), `replacement` (`required`, `not_allowed` or a phrase code)", body = ErrorResponse),
    )
)]
pub async fn create_keyword(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    ValidatedJson(request): ValidatedJson<KeywordRequest>,
) -> Result<(StatusCode, Json<KeywordResponse>), ApiError> {
    let keyword = state
        .admin_keywords
        .create_keyword
        .execute(CreateKeywordCommand {
            actor,
            input: request.into(),
        })
        .await?;
    Ok((StatusCode::CREATED, Json(keyword.into())))
}

#[utoipa::path(
    patch,
    path = "/api/v1/admin/keywords/{id}",
    tag = "admin",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Keyword id (UUID)")),
    request_body = KeywordRequest,
    responses(
        (status = 200, description = "Keyword replaced (every field); the next analysis uses it", body = KeywordResponse),
        (status = 400, description = "`invalid_json`", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
        (status = 404, description = "`not_found`", body = ErrorResponse),
        (status = 409, description = "`keyword_exists`", body = ErrorResponse),
        (status = 422, description = "Same field codes as `POST`", body = ErrorResponse),
    )
)]
pub async fn update_keyword(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    path: Result<Path<String>, PathRejection>,
    ValidatedJson(request): ValidatedJson<KeywordRequest>,
) -> Result<Json<KeywordResponse>, ApiError> {
    let keyword = state
        .admin_keywords
        .update_keyword
        .execute(UpdateKeywordCommand {
            actor,
            id: path_id(path),
            input: request.into(),
        })
        .await?;
    Ok(Json(keyword.into()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/keywords/{id}",
    tag = "admin",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Keyword id (UUID)")),
    responses(
        (status = 204, description = "Keyword deleted; the next analysis no longer uses it"),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
        (status = 404, description = "`not_found`", body = ErrorResponse),
    )
)]
pub async fn delete_keyword(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    path: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    state
        .admin_keywords
        .delete_keyword
        .execute(DeleteKeywordCommand {
            actor,
            id: path_id(path),
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/v1/admin/unrecognized-keywords",
    tag = "admin",
    security(("bearer_auth" = [])),
    params(PageParams),
    responses(
        (status = 200, description = "One page of the phrases written by at least 3 different users, most users first. Only the phrase and the number of users, never a sentence or a user", body = UnrecognizedKeywordListResponse),
        (status = 400, description = "`invalid_query`", body = ErrorResponse),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
        (status = 422, description = "`page`, `per_page`: `invalid` or `out_of_range`", body = ErrorResponse),
    )
)]
pub async fn list_unrecognized_keywords(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    QueryParams(params): QueryParams<PageParams>,
) -> Result<Json<UnrecognizedKeywordListResponse>, ApiError> {
    let paged = state
        .admin_keywords
        .list_unrecognized
        .execute(ListUnrecognizedQuery {
            actor,
            page: params.page,
            per_page: params.per_page,
        })
        .await?;
    Ok(Json(paged.into()))
}

#[utoipa::path(
    delete,
    path = "/api/v1/admin/unrecognized-keywords/{id}",
    tag = "admin",
    security(("bearer_auth" = [])),
    params(("id" = String, Path, description = "Unrecognised phrase id (UUID)")),
    responses(
        (status = 204, description = "Phrase dismissed (\"Bỏ qua\"); it comes back if 3 users write it again. Add it as a `stopword` to hide it for good"),
        (status = 401, description = "`unauthorized`", body = ErrorResponse),
        (status = 403, description = "`forbidden`", body = ErrorResponse),
        (status = 404, description = "`not_found`", body = ErrorResponse),
    )
)]
pub async fn dismiss_unrecognized_keyword(
    State(state): State<AppState>,
    AdminActor(actor): AdminActor,
    path: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    state
        .admin_keywords
        .dismiss_unrecognized
        .execute(DismissUnrecognizedCommand {
            actor,
            id: path_id(path),
        })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
