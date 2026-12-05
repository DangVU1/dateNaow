//! Errors returned by the couples use cases, and their mapping to HTTP.

use std::fmt;

use crate::modules::auth::application::AuthError;
use crate::modules::couples::domain::{CoupleRepoError, InviteCodeGenerationError, RedeemError};
use crate::shared::error::{ApiError, FieldErrors, display_chain};

/// Field of every invite-code error (`{"code": [...]}`).
pub const CODE_FIELD: &str = "code";
/// The typed code is not of the `MEO-XXXXXX` form (P14).
pub const INVALID_FORMAT: &str = "invalid_format";
/// No such code, or it was used, revoked or expired, or its creator is
/// already linked.
pub const INVALID_OR_EXPIRED: &str = "invalid_or_expired";
/// The redeemer created this code.
pub const OWN_CODE: &str = "own_code";
/// Field of the anniversary error.
pub const ANNIVERSARY_FIELD: &str = "anniversary_on";
/// The anniversary is after today (Vietnam time) or before 1950 (P24).
pub const OUT_OF_RANGE: &str = "out_of_range";
/// Field of the partner nickname error.
pub const NICKNAME_FIELD: &str = "nickname";
/// The nickname is over 30 characters after cleaning (DECISIONS #34).
pub const TOO_LONG: &str = "too_long";

#[derive(thiserror::Error)]
pub enum CouplesError {
    #[error("validation failed")]
    Validation(FieldErrors),
    /// The actor is in an active couple already.
    #[error("user is already linked")]
    AlreadyLinked,
    /// The actor is not in an active couple.
    #[error("user is not linked")]
    NotLinked,
    /// The actor has no pending note prompt of the answered kind (P25).
    #[error("no pending note prompt")]
    NoPendingPrompt,
    /// Too many redeem attempts (P14).
    #[error("rate limited, retry after {retry_after_secs}s")]
    RateLimited { retry_after_secs: u64 },
    /// Any unexpected failure. Only its `Display` chain is ever logged.
    #[error("internal couples error")]
    Internal(#[source] Box<dyn std::error::Error + Send + Sync>),
}

impl CouplesError {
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
/// which could hold an invite code.
impl fmt::Debug for CouplesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(fields) => f.debug_tuple("Validation").field(fields).finish(),
            Self::AlreadyLinked => f.write_str("AlreadyLinked"),
            Self::NotLinked => f.write_str("NotLinked"),
            Self::NoPendingPrompt => f.write_str("NoPendingPrompt"),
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

impl From<CoupleRepoError> for CouplesError {
    /// `AlreadyLinked` (from `replace_invite`) is a 409. `CodeCollision` and
    /// `ConcurrentReplace` are retried by `create_invite`; one that still
    /// reaches here is internal.
    fn from(error: CoupleRepoError) -> Self {
        match error {
            CoupleRepoError::AlreadyLinked => Self::AlreadyLinked,
            other => Self::internal(other),
        }
    }
}

impl From<RedeemError> for CouplesError {
    fn from(error: RedeemError) -> Self {
        match error {
            RedeemError::InvalidOrExpired => Self::field(CODE_FIELD, INVALID_OR_EXPIRED),
            RedeemError::OwnCode => Self::field(CODE_FIELD, OWN_CODE),
            RedeemError::AlreadyLinked => Self::AlreadyLinked,
            other @ RedeemError::Database(_) => Self::internal(other),
        }
    }
}

impl From<InviteCodeGenerationError> for CouplesError {
    fn from(error: InviteCodeGenerationError) -> Self {
        Self::internal(error)
    }
}

impl From<AuthError> for CouplesError {
    /// The attempt limiter only returns `RateLimited` or `Internal`.
    fn from(error: AuthError) -> Self {
        match error {
            AuthError::RateLimited { retry_after_secs } => Self::RateLimited { retry_after_secs },
            other => Self::internal(other),
        }
    }
}

impl From<CouplesError> for ApiError {
    fn from(error: CouplesError) -> Self {
        match error {
            CouplesError::Validation(fields) => Self::Validation(fields),
            CouplesError::AlreadyLinked => Self::Conflict("already_linked"),
            CouplesError::NotLinked => Self::NotFound,
            CouplesError::NoPendingPrompt => Self::NotFound,
            CouplesError::RateLimited { retry_after_secs } => {
                Self::RateLimited { retry_after_secs }
            }
            CouplesError::Internal(source) => {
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

    /// `Debug` holds an invite code; `Display` does not.
    #[derive(thiserror::Error)]
    #[error("inner")]
    struct Inner;

    impl fmt::Debug for Inner {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("Key (code)=(MEO-7K3QXD)")
        }
    }

    fn fields_of(error: CouplesError) -> FieldErrors {
        match error {
            CouplesError::Validation(fields) => fields,
            other => panic!("expected Validation, got {other:?}"),
        }
    }

    #[test]
    fn maps_each_variant_to_status_and_code() {
        let cases = [
            (
                CouplesError::field(CODE_FIELD, INVALID_FORMAT),
                422,
                "validation_error",
            ),
            (CouplesError::AlreadyLinked, 409, "already_linked"),
            (CouplesError::NotLinked, 404, "not_found"),
            (CouplesError::NoPendingPrompt, 404, "not_found"),
            (
                CouplesError::RateLimited {
                    retry_after_secs: 3600,
                },
                429,
                "rate_limited",
            ),
            (CouplesError::internal(Outer(Inner)), 500, "internal_error"),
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
    fn redeem_errors_become_code_field_errors_or_conflict() {
        assert_eq!(
            fields_of(RedeemError::InvalidOrExpired.into())[CODE_FIELD],
            [INVALID_OR_EXPIRED]
        );
        assert_eq!(
            fields_of(RedeemError::OwnCode.into())[CODE_FIELD],
            [OWN_CODE]
        );
        assert!(matches!(
            CouplesError::from(RedeemError::AlreadyLinked),
            CouplesError::AlreadyLinked
        ));
        assert!(matches!(
            CouplesError::from(RedeemError::Database(Box::new(Outer(Inner)))),
            CouplesError::Internal(_)
        ));
    }

    #[test]
    fn repo_errors_map_already_linked_to_409_and_the_rest_to_500() {
        assert!(matches!(
            CouplesError::from(CoupleRepoError::AlreadyLinked),
            CouplesError::AlreadyLinked
        ));
        for error in [
            CoupleRepoError::CodeCollision,
            CoupleRepoError::ConcurrentReplace,
            CoupleRepoError::Database(Box::new(Outer(Inner))),
        ] {
            let mapped = CouplesError::from(error);
            assert!(matches!(mapped, CouplesError::Internal(_)), "{mapped:?}");
        }
        let generation = CouplesError::from(InviteCodeGenerationError);
        assert_eq!(
            ApiError::from(generation).status(),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[test]
    fn limiter_errors_keep_retry_after_or_become_internal() {
        let limited = CouplesError::from(AuthError::RateLimited {
            retry_after_secs: 3600,
        });
        assert!(matches!(
            ApiError::from(limited),
            ApiError::RateLimited {
                retry_after_secs: 3600
            }
        ));
        let internal = CouplesError::from(AuthError::internal(Outer(Inner)));
        assert!(
            matches!(internal, CouplesError::Internal(_)),
            "{internal:?}"
        );
    }

    #[test]
    fn debug_prints_only_the_display_chain() {
        let error = CouplesError::from(CoupleRepoError::Database(Box::new(Outer(Inner))));
        let debug = format!("{error:?}");
        assert!(!debug.contains("MEO-"), "{debug}");
        assert_eq!(debug, r#"Internal("couple storage error: outer: inner")"#);

        let ApiError::Internal(inner) = ApiError::from(error) else {
            panic!("expected ApiError::Internal");
        };
        let logged = format!("{inner:?}");
        assert!(!logged.contains("MEO-"), "{logged}");
    }
}
