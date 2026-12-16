//! Errors returned by the gifts use cases, and their mapping to HTTP.

use std::fmt;

use crate::modules::gifts::domain::GiftIdeaRepoError;
use crate::modules::text_analysis::application::TextAnalysisError;
use crate::shared::actor::Forbidden;
use crate::shared::error::{ApiError, FieldErrors, display_chain};

#[derive(thiserror::Error)]
pub enum GiftsError {
    /// Invalid input: field name (as in the request) to error codes. Never
    /// holds the values themselves.
    #[error("validation failed")]
    Validation(FieldErrors),
    /// The actor is not an admin (P29).
    #[error("forbidden")]
    Forbidden,
    /// No gift idea has this id.
    #[error("not found")]
    NotFound,
    /// Any unexpected failure. Only its `Display` chain is ever logged.
    #[error("internal gifts error")]
    Internal(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Written by hand so `{:?}` never prints the `Debug` of an internal source,
/// which could hold row data (P63).
impl fmt::Debug for GiftsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(fields) => f.debug_tuple("Validation").field(fields).finish(),
            Self::Forbidden => f.write_str("Forbidden"),
            Self::NotFound => f.write_str("NotFound"),
            Self::Internal(error) => f
                .debug_tuple("Internal")
                .field(&display_chain(error.as_ref()))
                .finish(),
        }
    }
}

impl From<GiftIdeaRepoError> for GiftsError {
    fn from(error: GiftIdeaRepoError) -> Self {
        match error {
            GiftIdeaRepoError::NotFound => Self::NotFound,
            other @ GiftIdeaRepoError::Database(_) => Self::Internal(Box::new(other)),
        }
    }
}

/// The dictionary use cases `gifts` calls (the gift types). A non-admin
/// never gets that far (`require_admin` runs first), but a `Forbidden` from
/// there still maps to `Forbidden`; anything else is internal.
impl From<TextAnalysisError> for GiftsError {
    fn from(error: TextAnalysisError) -> Self {
        match error {
            TextAnalysisError::Forbidden => Self::Forbidden,
            other => Self::Internal(Box::new(other)),
        }
    }
}

impl From<Forbidden> for GiftsError {
    fn from(_: Forbidden) -> Self {
        Self::Forbidden
    }
}

impl From<GiftsError> for ApiError {
    fn from(error: GiftsError) -> Self {
        match error {
            GiftsError::Validation(fields) => Self::Validation(fields),
            GiftsError::Forbidden => Self::Forbidden,
            GiftsError::NotFound => Self::NotFound,
            GiftsError::Internal(source) => {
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
            (GiftsError::Validation(fields), 422, "validation_error"),
            (GiftsError::from(Forbidden), 403, "forbidden"),
            (
                GiftsError::from(GiftIdeaRepoError::NotFound),
                404,
                "not_found",
            ),
            (
                GiftsError::from(TextAnalysisError::Forbidden),
                403,
                "forbidden",
            ),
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
        let error = GiftsError::from(GiftIdeaRepoError::Database("boom".into()));
        assert_eq!(
            format!("{error:?}"),
            "Internal(\"gift idea storage error: boom\")"
        );
        let api = ApiError::from(error);
        assert_eq!(api.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(api.code(), "internal_error");

        let error = GiftsError::from(TextAnalysisError::NotFound);
        assert_eq!(format!("{error:?}"), "Internal(\"not found\")");
    }
}
