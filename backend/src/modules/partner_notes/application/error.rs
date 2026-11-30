//! Errors returned by the partner_notes use cases, and their mapping to HTTP.

use std::fmt;

use crate::modules::partner_notes::domain::PartnerNoteRepoError;
use crate::modules::text_analysis::application::TextAnalysisError;
use crate::shared::error::{ApiError, FieldErrors, display_chain};

#[derive(thiserror::Error)]
pub enum PartnerNotesError {
    #[error("validation failed")]
    Validation(FieldErrors),
    /// No note with this id belongs to the actor: it does not exist or it is
    /// someone else's. Both answer the same 404 (P23).
    #[error("partner note not found")]
    NotFound,
    /// The actor already has 100 notes (P21).
    #[error("partner note limit reached")]
    LimitReached,
    /// Any unexpected failure. Only its `Display` chain is ever logged.
    #[error("internal partner notes error")]
    Internal(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Written by hand so `{:?}` never prints the `Debug` of an internal source,
/// which could hold user text.
impl fmt::Debug for PartnerNotesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(fields) => f.debug_tuple("Validation").field(fields).finish(),
            Self::NotFound => f.write_str("NotFound"),
            Self::LimitReached => f.write_str("LimitReached"),
            Self::Internal(error) => f
                .debug_tuple("Internal")
                .field(&display_chain(error.as_ref()))
                .finish(),
        }
    }
}

impl From<PartnerNoteRepoError> for PartnerNotesError {
    fn from(error: PartnerNoteRepoError) -> Self {
        Self::Internal(Box::new(error))
    }
}

impl From<TextAnalysisError> for PartnerNotesError {
    fn from(error: TextAnalysisError) -> Self {
        Self::Internal(Box::new(error))
    }
}

impl From<PartnerNotesError> for ApiError {
    fn from(error: PartnerNotesError) -> Self {
        match error {
            PartnerNotesError::Validation(fields) => Self::Validation(fields),
            PartnerNotesError::NotFound => Self::NotFound,
            PartnerNotesError::LimitReached => Self::Conflict("limit_reached"),
            PartnerNotesError::Internal(source) => {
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
        fields.insert("body".to_owned(), vec!["required".to_owned()]);
        let cases = [
            (
                PartnerNotesError::Validation(fields),
                422,
                "validation_error",
            ),
            (PartnerNotesError::NotFound, 404, "not_found"),
            (PartnerNotesError::LimitReached, 409, "limit_reached"),
            (
                PartnerNotesError::from(PartnerNoteRepoError::Database("boom".into())),
                500,
                "internal_error",
            ),
        ];
        for (error, status, code) in cases {
            let label = format!("{error:?}");
            let api = ApiError::from(error);
            assert_eq!(
                api.status(),
                StatusCode::from_u16(status).unwrap(),
                "{label}"
            );
            assert_eq!(api.code(), code, "{label}");
        }
    }

    #[test]
    fn debug_prints_only_the_display_chain() {
        let error = PartnerNotesError::from(PartnerNoteRepoError::Database("boom".into()));
        assert_eq!(
            format!("{error:?}"),
            "Internal(\"partner note storage error: boom\")"
        );
    }
}
