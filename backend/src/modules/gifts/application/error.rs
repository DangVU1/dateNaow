//! Errors returned by the gifts use cases, and their mapping to HTTP.

use std::fmt;

use crate::modules::auth::application::error::AuthError;
use crate::modules::couples::application::CouplesError;
use crate::modules::date_plans::application::DatePlansError;
use crate::modules::gifts::domain::{GiftIdeaRepoError, GiftOccasionRepoError};
use crate::modules::partner_notes::application::PartnerNotesError;
use crate::modules::text_analysis::application::TextAnalysisError;
use crate::modules::users::application::UsersError;
use crate::modules::wishes::application::WishesError;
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
    /// No gift idea has this id; or an occasion the user does not have: a
    /// calendar key outside the user's own calendar, a casual key of
    /// another day, a plan the user may not see (the partner's surprise
    /// plan answers exactly like an unknown id, P59).
    #[error("not found")]
    NotFound,
    /// The occasion's plan has started or was cancelled.
    #[error("date plan is closed")]
    PlanClosed,
    /// A suggestion needs the occasion's gift budget first (P52).
    #[error("gift budget required")]
    BudgetRequired,
    /// "Chốt món này" while no gift is being shown for the occasion.
    #[error("no gift is being shown")]
    NoSuggestion,
    /// Too many gift suggestions (O13, P60).
    #[error("rate limited, retry after {retry_after_secs}s")]
    RateLimited { retry_after_secs: u64 },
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
            Self::PlanClosed => f.write_str("PlanClosed"),
            Self::BudgetRequired => f.write_str("BudgetRequired"),
            Self::NoSuggestion => f.write_str("NoSuggestion"),
            Self::RateLimited { retry_after_secs } => f
                .debug_struct("RateLimited")
                .field("retry_after_secs", retry_after_secs)
                .finish(),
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

impl GiftsError {
    /// One field with one error code, as `Validation`.
    pub fn field(name: &str, code: &str) -> Self {
        let mut fields = FieldErrors::new();
        fields.insert(name.to_owned(), vec![code.to_owned()]);
        Self::Validation(fields)
    }

    fn internal(error: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self::Internal(Box::new(error))
    }
}

/// `NoCurrent` is "no gift shown"; `CoupleChanged` reaches here only when
/// the use case already built its request again once (an unlink or a link
/// at that very moment, twice): internal.
impl From<GiftOccasionRepoError> for GiftsError {
    fn from(error: GiftOccasionRepoError) -> Self {
        match error {
            GiftOccasionRepoError::NoCurrent => Self::NoSuggestion,
            other => Self::internal(other),
        }
    }
}

/// The plan reads and the plan gift budget (`SetGiftBudgetHandler`): a
/// plan the user may not see is `NotFound`, a closed one `PlanClosed`, and
/// the budget's field errors keep their field (`amount_vnd`).
impl From<DatePlansError> for GiftsError {
    fn from(error: DatePlansError) -> Self {
        match error {
            DatePlansError::Validation(fields) => Self::Validation(fields),
            DatePlansError::NotFound => Self::NotFound,
            DatePlansError::PlanClosed => Self::PlanClosed,
            other => Self::internal(other),
        }
    }
}

/// The reads of other modules (couple, notes, wishes) only fail on storage.
impl From<CouplesError> for GiftsError {
    fn from(error: CouplesError) -> Self {
        Self::internal(error)
    }
}

impl From<PartnerNotesError> for GiftsError {
    fn from(error: PartnerNotesError) -> Self {
        Self::internal(error)
    }
}

impl From<WishesError> for GiftsError {
    fn from(error: WishesError) -> Self {
        Self::internal(error)
    }
}

impl From<UsersError> for GiftsError {
    /// Reading the signed-in user's gender: the account behind a valid
    /// token is always there, so any error is internal.
    fn from(error: UsersError) -> Self {
        Self::internal(error)
    }
}

impl From<AuthError> for GiftsError {
    /// The attempt limiter only returns `RateLimited` or `Internal`.
    fn from(error: AuthError) -> Self {
        match error {
            AuthError::RateLimited { retry_after_secs } => Self::RateLimited { retry_after_secs },
            other => Self::internal(other),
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
            GiftsError::PlanClosed => Self::Conflict("plan_closed"),
            GiftsError::BudgetRequired => Self::Conflict("budget_required"),
            GiftsError::NoSuggestion => Self::Conflict("no_suggestion"),
            GiftsError::RateLimited { retry_after_secs } => Self::RateLimited { retry_after_secs },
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
            (GiftsError::PlanClosed, 409, "plan_closed"),
            (GiftsError::BudgetRequired, 409, "budget_required"),
            (GiftsError::NoSuggestion, 409, "no_suggestion"),
            (
                GiftsError::from(GiftOccasionRepoError::NoCurrent),
                409,
                "no_suggestion",
            ),
            (GiftsError::from(DatePlansError::NotFound), 404, "not_found"),
            (
                GiftsError::from(DatePlansError::PlanClosed),
                409,
                "plan_closed",
            ),
            (
                GiftsError::RateLimited {
                    retry_after_secs: 60,
                },
                429,
                "rate_limited",
            ),
            (
                GiftsError::from(GiftOccasionRepoError::CoupleChanged),
                500,
                "internal_error",
            ),
            (
                GiftsError::field("occasion", "invalid"),
                422,
                "validation_error",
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
