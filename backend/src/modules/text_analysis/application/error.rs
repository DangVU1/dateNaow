//! Errors returned by the text_analysis use cases, and their mapping to HTTP.

use std::fmt;

use crate::modules::text_analysis::domain::{KeywordRepoError, UnrecognizedRepoError};
use crate::shared::error::{ApiError, display_chain};

#[derive(thiserror::Error)]
pub enum TextAnalysisError {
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
            Self::Internal(error) => f
                .debug_tuple("Internal")
                .field(&display_chain(error.as_ref()))
                .finish(),
        }
    }
}

impl From<KeywordRepoError> for TextAnalysisError {
    fn from(error: KeywordRepoError) -> Self {
        Self::Internal(Box::new(error))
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
