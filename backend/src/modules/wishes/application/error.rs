//! Errors returned by the wishes use cases, and their mapping to HTTP.

use std::fmt;

use crate::modules::couples::domain::CoupleRepoError;
use crate::modules::text_analysis::application::TextAnalysisError;
use crate::modules::wishes::domain::WishRepoError;
use crate::shared::error::{ApiError, FieldErrors, display_chain};

#[derive(thiserror::Error)]
pub enum WishesError {
    #[error("validation failed")]
    Validation(FieldErrors),
    /// No wish with this id belongs to the actor: it does not exist or it is
    /// someone else's. Both answer the same 404 (P23).
    #[error("wish not found")]
    NotFound,
    /// The actor already has 100 wishes (P21).
    #[error("wish limit reached")]
    LimitReached,
    /// Any unexpected failure. Only its `Display` chain is ever logged.
    #[error("internal wishes error")]
    Internal(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Written by hand so `{:?}` never prints the `Debug` of an internal source,
/// which could hold user text.
impl fmt::Debug for WishesError {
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

impl From<WishRepoError> for WishesError {
    fn from(error: WishRepoError) -> Self {
        Self::Internal(Box::new(error))
    }
}

impl From<CoupleRepoError> for WishesError {
    /// Only `partner_of` is called from this module, which fails only on
    /// storage: any couples error is internal here.
    fn from(error: CoupleRepoError) -> Self {
        Self::Internal(Box::new(error))
    }
}

impl From<TextAnalysisError> for WishesError {
    fn from(error: TextAnalysisError) -> Self {
        Self::Internal(Box::new(error))
    }
}

impl From<WishesError> for ApiError {
    fn from(error: WishesError) -> Self {
        match error {
            WishesError::Validation(fields) => Self::Validation(fields),
            WishesError::NotFound => Self::NotFound,
            WishesError::LimitReached => Self::Conflict("limit_reached"),
            WishesError::Internal(source) => {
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
            (WishesError::Validation(fields), 422, "validation_error"),
            (WishesError::NotFound, 404, "not_found"),
            (WishesError::LimitReached, 409, "limit_reached"),
            (
                WishesError::from(WishRepoError::Database("boom".into())),
                500,
                "internal_error",
            ),
            (
                WishesError::from(CoupleRepoError::Database("boom".into())),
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
        let error = WishesError::from(WishRepoError::Database("boom".into()));
        assert_eq!(
            format!("{error:?}"),
            "Internal(\"wish storage error: boom\")"
        );
    }
}
