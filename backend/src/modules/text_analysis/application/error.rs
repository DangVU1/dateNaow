//! Errors returned by the text_analysis use cases, and their mapping to HTTP.

use std::fmt;

use crate::modules::text_analysis::domain::{KeywordRepoError, UnrecognizedRepoError};
use crate::shared::actor::Forbidden;
use crate::shared::error::{ApiError, FieldErrors, display_chain};

#[derive(thiserror::Error)]
pub enum TextAnalysisError {
    /// Invalid admin input: field name to error codes. Never holds the
    /// values themselves.
    #[error("validation failed")]
    Validation(FieldErrors),
    /// The actor is not an admin (P29).
    #[error("forbidden")]
    Forbidden,
    /// No keyword or unrecognised phrase has this id.
    #[error("not found")]
    NotFound,
    /// Another keyword has the same kind and phrase.
    #[error("keyword already exists")]
    KeywordExists,
    /// Any unexpected failure, e.g. the dictionary could not be loaded. Only
    /// its `Display` chain is ever logged.
    #[error("internal text analysis error")]
    Internal(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Written by hand so `{:?}` never prints the `Debug` of an internal source,
/// which could hold user text.
impl fmt::Debug for TextAnalysisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(fields) => f.debug_tuple("Validation").field(fields).finish(),
            Self::Forbidden => f.write_str("Forbidden"),
            Self::NotFound => f.write_str("NotFound"),
            Self::KeywordExists => f.write_str("KeywordExists"),
            Self::Internal(error) => f
                .debug_tuple("Internal")
                .field(&display_chain(error.as_ref()))
                .finish(),
        }
    }
}

impl From<KeywordRepoError> for TextAnalysisError {
    fn from(error: KeywordRepoError) -> Self {
        match error {
            KeywordRepoError::Exists => Self::KeywordExists,
            KeywordRepoError::NotFound => Self::NotFound,
            other @ KeywordRepoError::Database(_) => Self::Internal(Box::new(other)),
        }
    }
}

impl From<Forbidden> for TextAnalysisError {
    fn from(_: Forbidden) -> Self {
        Self::Forbidden
    }
}

impl From<UnrecognizedRepoError> for TextAnalysisError {
    fn from(error: UnrecognizedRepoError) -> Self {
        Self::Internal(Box::new(error))
    }
}

impl From<TextAnalysisError> for ApiError {
    fn from(error: TextAnalysisError) -> Self {
        match error {
            TextAnalysisError::Validation(fields) => Self::Validation(fields),
            TextAnalysisError::Forbidden => Self::Forbidden,
            TextAnalysisError::NotFound => Self::NotFound,
            TextAnalysisError::KeywordExists => Self::Conflict("keyword_exists"),
            TextAnalysisError::Internal(source) => {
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
        fields.insert("phrase".to_owned(), vec!["required".to_owned()]);
        let cases = [
            (
                TextAnalysisError::Validation(fields),
                422,
                "validation_error",
            ),
            (TextAnalysisError::from(Forbidden), 403, "forbidden"),
            (
                TextAnalysisError::from(KeywordRepoError::NotFound),
                404,
                "not_found",
            ),
            (
                TextAnalysisError::from(KeywordRepoError::Exists),
                409,
                "keyword_exists",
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
    fn internal_maps_to_500() {
        let error = TextAnalysisError::from(KeywordRepoError::Database("boom".into()));
        let api = ApiError::from(error);
        assert_eq!(api.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(api.code(), "internal_error");
    }

    #[test]
    fn debug_prints_only_the_display_chain() {
        let error = TextAnalysisError::from(UnrecognizedRepoError::Database("boom".into()));
        assert_eq!(
            format!("{error:?}"),
            "Internal(\"unrecognised phrase storage error: boom\")"
        );
    }
}
