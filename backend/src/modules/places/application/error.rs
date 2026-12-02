//! Errors returned by the places use cases, and their mapping to HTTP.

use std::fmt;

use crate::modules::places::domain::PlaceRepoError;
use crate::shared::actor::Forbidden;
use crate::shared::error::{ApiError, FieldErrors, display_chain};

#[derive(thiserror::Error)]
pub enum PlacesError {
    /// Invalid input: field name (as in the request) to error codes. Never
    /// holds the values themselves.
    #[error("validation failed")]
    Validation(FieldErrors),
    /// The actor is not an admin (P29).
    #[error("forbidden")]
    Forbidden,
    /// No place has this id.
    #[error("not found")]
    NotFound,
    /// The photo is over `MAX_PHOTO_BYTES` (P39).
    #[error("photo too large")]
    PhotoTooLarge,
    /// Any unexpected failure. Only its `Display` chain is ever logged.
    #[error("internal places error")]
    Internal(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Written by hand so `{:?}` never prints the `Debug` of an internal source,
/// which could hold row data (P43).
impl fmt::Debug for PlacesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(fields) => f.debug_tuple("Validation").field(fields).finish(),
            Self::Forbidden => f.write_str("Forbidden"),
            Self::NotFound => f.write_str("NotFound"),
            Self::PhotoTooLarge => f.write_str("PhotoTooLarge"),
            Self::Internal(error) => f
                .debug_tuple("Internal")
                .field(&display_chain(error.as_ref()))
                .finish(),
        }
    }
}

impl From<PlaceRepoError> for PlacesError {
    fn from(error: PlaceRepoError) -> Self {
        match error {
            PlaceRepoError::NotFound => Self::NotFound,
            other @ (PlaceRepoError::Database(_) | PlaceRepoError::Unconfirmed(_)) => {
                Self::Internal(Box::new(other))
            }
        }
    }
}

impl From<Forbidden> for PlacesError {
    fn from(_: Forbidden) -> Self {
        Self::Forbidden
    }
}

impl From<PlacesError> for ApiError {
    fn from(error: PlacesError) -> Self {
        match error {
            PlacesError::Validation(fields) => Self::Validation(fields),
            PlacesError::Forbidden => Self::Forbidden,
            PlacesError::NotFound => Self::NotFound,
            PlacesError::PhotoTooLarge => Self::PayloadTooLarge,
            PlacesError::Internal(source) => {
                Self::Internal(anyhow::anyhow!(display_chain(source.as_ref())))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;

    use super::*;

    #[test]
    fn maps_each_variant_to_status_and_code() {
        let mut fields = FieldErrors::new();
        fields.insert("name".to_owned(), vec!["required".to_owned()]);
        let cases = [
            (PlacesError::Validation(fields), 422, "validation_error"),
            (PlacesError::from(Forbidden), 403, "forbidden"),
            (
                PlacesError::from(PlaceRepoError::NotFound),
                404,
                "not_found",
            ),
            (PlacesError::PhotoTooLarge, 413, "payload_too_large"),
        ];
        for (error, status, code) in cases {
            let label = format!("{error:?}");
            let api = ApiError::from(error);
            assert_eq!(api.status().as_u16(), status, "{label}");
            assert_eq!(api.code(), code, "{label}");
        }
    }

    #[test]
    fn internal_maps_to_500_and_debug_prints_only_the_display_chain() {
        let error = PlacesError::from(PlaceRepoError::Database("boom".into()));
        assert_eq!(
            format!("{error:?}"),
            "Internal(\"place storage error: boom\")"
        );
        let api = ApiError::from(error);
        assert_eq!(api.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(api.code(), "internal_error");
    }
}
