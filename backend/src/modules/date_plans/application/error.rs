//! Errors returned by the date plan use cases, and their mapping to HTTP.

use std::fmt;

use crate::modules::auth::application::AuthError;
use crate::modules::couples::application::CouplesError;
use crate::modules::date_plans::domain::DatePlanRepoError;
use crate::modules::partner_notes::application::PartnerNotesError;
use crate::modules::places::application::PlacesError;
use crate::shared::error::{ApiError, FieldErrors, display_chain};

#[derive(thiserror::Error)]
pub enum DatePlansError {
    /// Invalid input: field name (as in the request) to error codes. Never
    /// holds the values themselves.
    #[error("validation failed")]
    Validation(FieldErrors),
    /// No such plan, or the user may not see it: a stranger, an admin, or
    /// the partner on a surprise plan (P31: never 403).
    #[error("not found")]
    NotFound,
    /// A together plan needs an active couple (P31).
    #[error("user is not linked")]
    NotLinked,
    /// The plan is past or cancelled, or its couple has unlinked: read only.
    #[error("date plan is closed")]
    PlanClosed,
    /// The operation is for the other mode, e.g. a partner area on a
    /// together plan.
    #[error("operation does not fit the plan mode")]
    WrongMode,
    /// The plan already has a pending pick (P36).
    #[error("a pick is already pending")]
    PickPending,
    /// The catalogue place does not exist or is hidden (P35).
    #[error("place is unavailable")]
    PlaceUnavailable,
    /// The viewer has not shared a location yet (P34, Task 6).
    #[error("location required")]
    LocationRequired,
    /// The plan holds `MAX_ITEMS_PER_PLAN` lines already (P35).
    #[error("chat item limit reached")]
    LimitReached,
    /// The proposer answering their own pick, or the partner withdrawing
    /// it. Only for a user who sees the plan (P36).
    #[error("not this user's turn")]
    NotYourTurn,
    /// Too many attempts (P44, DECISIONS #41).
    #[error("rate limited, retry after {retry_after_secs}s")]
    RateLimited { retry_after_secs: u64 },
    /// Any unexpected failure. Only its `Display` chain is ever logged.
    #[error("internal date plans error")]
    Internal(#[source] Box<dyn std::error::Error + Send + Sync>),
}

impl DatePlansError {
    /// A 422 with one code for one field.
    pub fn field(field: &str, code: &str) -> Self {
        let mut fields = FieldErrors::new();
        fields.insert(field.to_owned(), vec![code.to_owned()]);
        Self::Validation(fields)
    }

    pub fn internal(error: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self::Internal(Box::new(error))
    }
}

/// Written by hand so `{:?}` never prints the `Debug` of an internal source,
/// which could hold row data such as a budget or a custom place (P43).
impl fmt::Debug for DatePlansError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Validation(fields) => return f.debug_tuple("Validation").field(fields).finish(),
            Self::NotFound => "NotFound",
            Self::NotLinked => "NotLinked",
            Self::PlanClosed => "PlanClosed",
            Self::WrongMode => "WrongMode",
            Self::PickPending => "PickPending",
            Self::PlaceUnavailable => "PlaceUnavailable",
            Self::LocationRequired => "LocationRequired",
            Self::LimitReached => "LimitReached",
            Self::NotYourTurn => "NotYourTurn",
            Self::RateLimited { retry_after_secs } => {
                return f
                    .debug_struct("RateLimited")
                    .field("retry_after_secs", retry_after_secs)
                    .finish();
            }
            Self::Internal(error) => {
                return f
                    .debug_tuple("Internal")
                    .field(&display_chain(error.as_ref()))
                    .finish();
            }
        };
        f.write_str(name)
    }
}

/// Field of the error for content a route cannot write (see `InvalidContent`).
pub const CONTENT_FIELD: &str = "content";
/// Field of the error for a chat line that cannot be picked (plan 3 Task 7).
pub const ITEM_ID_FIELD: &str = "item_id";
/// Code of a value that is not acceptable here.
pub const INVALID: &str = "invalid";

impl From<DatePlanRepoError> for DatePlansError {
    /// Every variant is mapped explicitly, so a new repository error must be
    /// placed here on purpose.
    fn from(error: DatePlanRepoError) -> Self {
        match error {
            DatePlanRepoError::NotFound => Self::NotFound,
            DatePlanRepoError::NotLinked => Self::NotLinked,
            DatePlanRepoError::Closed => Self::PlanClosed,
            DatePlanRepoError::WrongMode => Self::WrongMode,
            // A system line from a user, or a non-place when confirming. No
            // request body can express either (system lines have no request
            // shape; confirm takes a place only), so this is a 422 on the
            // content rather than a 500 should a route ever allow it.
            DatePlanRepoError::InvalidContent => Self::field(CONTENT_FIELD, INVALID),
            // A line that is not a place card of this plan: 422 `item_id`
            // `invalid` (plan 3 Task 7).
            DatePlanRepoError::ItemNotPickable => Self::field(ITEM_ID_FIELD, INVALID),
            DatePlanRepoError::PlaceUnavailable => Self::PlaceUnavailable,
            DatePlanRepoError::PickPending => Self::PickPending,
            // Answering a pick that is no longer pending is a 404 (plan 3
            // Task 7); withdrawing one is idempotent and never gets here.
            DatePlanRepoError::PickNotPending => Self::NotFound,
            DatePlanRepoError::NotYourTurn => Self::NotYourTurn,
            DatePlanRepoError::LimitReached => Self::LimitReached,
            other @ DatePlanRepoError::Database(_) => Self::internal(other),
        }
    }
}

impl From<PlacesError> for DatePlansError {
    /// Date plans only read the catalogue through `PlaceCatalog`, which
    /// fails only on storage errors; any error from it is internal here.
    fn from(error: PlacesError) -> Self {
        match error {
            PlacesError::Validation(_)
            | PlacesError::Forbidden
            | PlacesError::NotFound
            | PlacesError::PhotoTooLarge
            | PlacesError::Internal(_) => Self::internal(error),
        }
    }
}

impl From<PartnerNotesError> for DatePlansError {
    /// Date plans only read the viewer's own note tags through
    /// `GetPartnerTagsHandler` (P44), which fails only on storage or
    /// dictionary errors; any error from it is internal here.
    fn from(error: PartnerNotesError) -> Self {
        match error {
            PartnerNotesError::Validation(_)
            | PartnerNotesError::NotFound
            | PartnerNotesError::LimitReached
            | PartnerNotesError::Internal(_) => Self::internal(error),
        }
    }
}

impl From<CouplesError> for DatePlansError {
    /// Date plans only read the viewer's own nickname for the partner
    /// through `GetMyNicknameForPartnerHandler`, which fails only on storage
    /// errors; any error from it is internal here. `CouplesError`'s `Debug`
    /// prints only the `Display` chain.
    fn from(error: CouplesError) -> Self {
        match error {
            CouplesError::Validation(_)
            | CouplesError::AlreadyLinked
            | CouplesError::NotLinked
            | CouplesError::NoPendingPrompt
            | CouplesError::RateLimited { .. }
            | CouplesError::Internal(_) => Self::internal(error),
        }
    }
}

impl From<AuthError> for DatePlansError {
    /// The attempt limiter only returns `RateLimited` or `Internal`.
    fn from(error: AuthError) -> Self {
        match error {
            AuthError::RateLimited { retry_after_secs } => Self::RateLimited { retry_after_secs },
            other => Self::internal(other),
        }
    }
}

impl From<DatePlansError> for ApiError {
    fn from(error: DatePlansError) -> Self {
        match error {
            DatePlansError::Validation(fields) => Self::Validation(fields),
            DatePlansError::NotFound => Self::NotFound,
            DatePlansError::NotLinked => Self::Conflict("not_linked"),
            DatePlansError::PlanClosed => Self::Conflict("plan_closed"),
            DatePlansError::WrongMode => Self::Conflict("wrong_mode"),
            DatePlansError::PickPending => Self::Conflict("pick_pending"),
            DatePlansError::PlaceUnavailable => Self::Conflict("place_unavailable"),
            DatePlansError::LocationRequired => Self::Conflict("location_required"),
            DatePlansError::LimitReached => Self::Conflict("limit_reached"),
            DatePlansError::NotYourTurn => Self::ForbiddenCode("not_your_turn"),
            DatePlansError::RateLimited { retry_after_secs } => {
                Self::RateLimited { retry_after_secs }
            }
            DatePlansError::Internal(source) => {
                Self::Internal(anyhow::anyhow!(display_chain(source.as_ref())))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;

    use super::*;

    #[derive(Debug, thiserror::Error)]
    #[error("outer")]
    struct Outer(#[source] Inner);

    /// `Debug` holds a budget; `Display` does not.
    #[derive(thiserror::Error)]
    #[error("inner")]
    struct Inner;

    impl fmt::Debug for Inner {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("Failing row contains (4444444)")
        }
    }

    fn api(error: DatePlansError) -> (u16, &'static str) {
        let api = ApiError::from(error);
        (api.status().as_u16(), api.code())
    }

    #[test]
    fn maps_each_variant_to_status_and_code() {
        let cases = [
            (
                DatePlansError::field("mode", "invalid_choice"),
                422,
                "validation_error",
            ),
            (DatePlansError::NotFound, 404, "not_found"),
            (DatePlansError::NotLinked, 409, "not_linked"),
            (DatePlansError::PlanClosed, 409, "plan_closed"),
            (DatePlansError::WrongMode, 409, "wrong_mode"),
            (DatePlansError::PickPending, 409, "pick_pending"),
            (DatePlansError::PlaceUnavailable, 409, "place_unavailable"),
            (DatePlansError::LocationRequired, 409, "location_required"),
            (DatePlansError::LimitReached, 409, "limit_reached"),
            (DatePlansError::NotYourTurn, 403, "not_your_turn"),
            (
                DatePlansError::RateLimited {
                    retry_after_secs: 600,
                },
                429,
                "rate_limited",
            ),
            (
                DatePlansError::internal(Outer(Inner)),
                500,
                "internal_error",
            ),
        ];
        for (error, status, code) in cases {
            let label = format!("{error:?}");
            assert_eq!(api(error), (status, code), "{label}");
        }
    }

    #[test]
    fn maps_every_repository_error() {
        let cases = [
            (DatePlanRepoError::NotFound, 404, "not_found"),
            (DatePlanRepoError::NotLinked, 409, "not_linked"),
            (DatePlanRepoError::Closed, 409, "plan_closed"),
            (DatePlanRepoError::WrongMode, 409, "wrong_mode"),
            (DatePlanRepoError::InvalidContent, 422, "validation_error"),
            (DatePlanRepoError::ItemNotPickable, 422, "validation_error"),
            (
                DatePlanRepoError::PlaceUnavailable,
                409,
                "place_unavailable",
            ),
            (DatePlanRepoError::PickPending, 409, "pick_pending"),
            (DatePlanRepoError::PickNotPending, 404, "not_found"),
            (DatePlanRepoError::NotYourTurn, 403, "not_your_turn"),
            (DatePlanRepoError::LimitReached, 409, "limit_reached"),
            (
                DatePlanRepoError::Database(Box::new(Outer(Inner))),
                500,
                "internal_error",
            ),
        ];
        for (error, status, code) in cases {
            let label = format!("{error:?}");
            assert_eq!(api(error.into()), (status, code), "{label}");
        }
        let fields = |error: DatePlanRepoError| match DatePlansError::from(error) {
            DatePlansError::Validation(fields) => fields,
            other => panic!("expected Validation, got {other:?}"),
        };
        assert_eq!(
            fields(DatePlanRepoError::ItemNotPickable)[ITEM_ID_FIELD],
            [INVALID]
        );
        assert_eq!(
            fields(DatePlanRepoError::InvalidContent)[CONTENT_FIELD],
            [INVALID]
        );
    }

    #[test]
    fn limiter_and_catalogue_errors() {
        assert_eq!(
            api(DatePlansError::from(AuthError::RateLimited {
                retry_after_secs: 3600
            })),
            (429, "rate_limited")
        );
        let internal = DatePlansError::from(AuthError::internal(Outer(Inner)));
        assert!(
            matches!(internal, DatePlansError::Internal(_)),
            "{internal:?}"
        );
        for error in [
            PlacesError::NotFound,
            PlacesError::Internal(Box::new(Outer(Inner))),
        ] {
            let mapped = DatePlansError::from(error);
            assert!(matches!(mapped, DatePlansError::Internal(_)), "{mapped:?}");
        }
    }

    #[test]
    fn debug_prints_only_the_display_chain() {
        let error = DatePlansError::from(DatePlanRepoError::Database(Box::new(Outer(Inner))));
        let debug = format!("{error:?}");
        assert!(!debug.contains("4444444"), "{debug}");
        assert_eq!(
            debug,
            r#"Internal("date plan storage error: outer: inner")"#
        );
        let ApiError::Internal(inner) = ApiError::from(error) else {
            panic!("expected ApiError::Internal");
        };
        assert!(!format!("{inner:?}").contains("4444444"));
        assert_eq!(
            ApiError::from(DatePlansError::NotFound).status(),
            StatusCode::NOT_FOUND
        );
    }
}
