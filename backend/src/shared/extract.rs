//! Request extractors that reject with the JSON error envelope.

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{FromRequest, FromRequestParts, Query, Request};
use axum::http::StatusCode;
use axum::http::request::Parts;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use validator::Validate;

use crate::shared::error::ApiError;

/// A JSON body that is deserialized and then validated with `validator`.
///
/// - Malformed JSON, wrong types, missing fields and a missing
///   `Content-Type: application/json` all give 400 `invalid_json`. (Axum's
///   own `Json` answers 422 for type errors; 422 is kept for rule violations.)
/// - A body over the `DefaultBodyLimit` gives 413 `payload_too_large`.
/// - Failed validation gives 422 `validation_error` with field codes.
#[derive(Debug, Clone, Copy, Default)]
pub struct ValidatedJson<T>(pub T);

impl<S, T> FromRequest<S> for ValidatedJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned + Validate,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let Json(value) = Json::<T>::from_request(req, state)
            .await
            .map_err(json_rejection_to_api_error)?;
        value.validate()?;
        Ok(Self(value))
    }
}

fn json_rejection_to_api_error(rejection: JsonRejection) -> ApiError {
    match rejection {
        JsonRejection::JsonSyntaxError(_)
        | JsonRejection::JsonDataError(_)
        | JsonRejection::MissingJsonContentType(_) => ApiError::BadRequest("invalid_json"),
        // In axum 0.8 the body limit surfaces here as
        // `BytesRejection::FailedToBufferBody(LengthLimitError)` with status 413.
        JsonRejection::BytesRejection(inner) if inner.status() == StatusCode::PAYLOAD_TOO_LARGE => {
            ApiError::PayloadTooLarge
        }
        // Other buffering failures (e.g. the client aborted the upload).
        JsonRejection::BytesRejection(_) => ApiError::BadRequest("bad_request"),
        // `JsonRejection` is non-exhaustive.
        _ => ApiError::BadRequest("bad_request"),
    }
}

/// Query-string parameters (project convention, DECISIONS #28):
///
/// - A query string that cannot be read at all, e.g. a repeated key
///   (`?page=1&page=2`), gives 400 `invalid_query`.
/// - Declare the fields as `Option<String>` and let the use case parse them,
///   so a value that does not parse (`?page=abc`) gives 422 with the field
///   name and the code `invalid`, after the use case's permission check.
///
/// Put it after the authentication extractor in a handler's arguments, so an
/// anonymous or forbidden request is rejected first.
#[derive(Debug, Clone, Copy, Default)]
pub struct QueryParams<T>(pub T);

impl<S, T> FromRequestParts<S> for QueryParams<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        Query::<T>::from_request_parts(parts, state)
            .await
            .map(|Query(params)| Self(params))
            .map_err(|_| ApiError::BadRequest("invalid_query"))
    }
}

/// For `#[serde(default, deserialize_with = "double_option")]` on an
/// `Option<Option<T>>` field, so a PATCH body can tell three cases apart:
/// field missing (`None`), `null` (`Some(None)`) and a value (`Some(Some(v))`).
/// Without it serde reads `null` as a missing field.
pub fn double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[cfg(test)]
mod tests {
    use axum::extract::FromRequestParts;
    use axum::http::Request;
    use serde::Deserialize;
    use serde_json::json;

    use super::{QueryParams, double_option};
    use crate::shared::error::ApiError;

    #[derive(Debug, Deserialize)]
    struct Params {
        page: Option<String>,
    }

    async fn query(uri: &str) -> Result<QueryParams<Params>, ApiError> {
        let (mut parts, ()) = Request::builder()
            .uri(uri)
            .body(())
            .expect("request")
            .into_parts();
        QueryParams::<Params>::from_request_parts(&mut parts, &()).await
    }

    #[tokio::test]
    async fn query_params_keep_values_as_written() {
        let QueryParams(params) = query("/x?page=abc&other=1").await.expect("readable");
        assert_eq!(params.page.as_deref(), Some("abc"));
        let QueryParams(params) = query("/x").await.expect("empty query");
        assert_eq!(params.page, None);
    }

    #[tokio::test]
    async fn unreadable_query_is_400_invalid_query() {
        let error = query("/x?page=1&page=2").await.expect_err("repeated key");
        assert!(
            matches!(error, ApiError::BadRequest("invalid_query")),
            "{error:?}"
        );
    }

    #[derive(Debug, Deserialize)]
    struct Patch {
        #[serde(default, deserialize_with = "double_option")]
        value: Option<Option<String>>,
    }

    fn parse(body: serde_json::Value) -> Option<Option<String>> {
        serde_json::from_value::<Patch>(body)
            .expect("valid patch body")
            .value
    }

    #[test]
    fn missing_field_is_none() {
        assert_eq!(parse(json!({})), None);
    }

    #[test]
    fn null_is_some_none() {
        assert_eq!(parse(json!({ "value": null })), Some(None));
    }

    #[test]
    fn value_is_some_some() {
        assert_eq!(
            parse(json!({ "value": "female" })),
            Some(Some("female".to_owned()))
        );
    }

    #[test]
    fn wrong_type_is_an_error() {
        assert!(serde_json::from_value::<Patch>(json!({ "value": 3 })).is_err());
    }
}
