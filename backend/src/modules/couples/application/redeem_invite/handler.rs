use std::sync::Arc;

use crate::modules::auth::application::services::attempt_limiter::{
    AttemptLimiter, COUPLE_REDEEM_ACTION, COUPLE_REDEEM_PER_IP, COUPLE_REDEEM_PER_USER, LimitKey,
};
use crate::modules::auth::domain::AttemptRepository;
use crate::modules::couples::application::CouplesError;
use crate::modules::couples::application::error::{CODE_FIELD, INVALID_FORMAT};
use crate::modules::couples::application::redeem_invite::RedeemInviteCommand;
use crate::modules::couples::domain::{CoupleRepository, CoupleView, InviteCode};
use crate::shared::clock::Clock;

/// Longer input is rejected as `invalid_format` without being parsed. A
/// loosely typed code (`"m e o - 7 k 3 - q x d"`) is well under this.
pub const MAX_CODE_INPUT_CHARS: usize = 64;

pub struct RedeemInviteHandler<R, A: AttemptRepository> {
    couples: R,
    limiter: AttemptLimiter<A>,
    clock: Arc<dyn Clock>,
}

impl<R, A> RedeemInviteHandler<R, A>
where
    R: CoupleRepository,
    A: AttemptRepository,
{
    pub fn new(couples: R, limiter: AttemptLimiter<A>, clock: Arc<dyn Clock>) -> Self {
        Self {
            couples,
            limiter,
            clock,
        }
    }

    /// 1. Counts the attempt per account and per IP (P14), **before** the
    ///    code is looked at, so malformed input is counted too.
    /// 2. Rejects input that is too long or not a code: `invalid_format`.
    /// 3. Redeems: `invalid_or_expired`, `own_code` or `AlreadyLinked`
    ///    (repository rules, DECISIONS #27).
    pub async fn execute(&self, command: RedeemInviteCommand) -> Result<CoupleView, CouplesError> {
        let user_id = command.actor.user_id;
        let user_key = LimitKey::user(COUPLE_REDEEM_ACTION, user_id, COUPLE_REDEEM_PER_USER);
        let ip_key = LimitKey::ip(
            COUPLE_REDEEM_ACTION,
            command.client_ip,
            COUPLE_REDEEM_PER_IP,
        );
        self.limiter.acquire(&[&[user_key, ip_key]]).await?;

        if command.code.chars().count() > MAX_CODE_INPUT_CHARS {
            return Err(CouplesError::field(CODE_FIELD, INVALID_FORMAT));
        }
        let code = InviteCode::parse_user_input(&command.code)
            .map_err(|_| CouplesError::field(CODE_FIELD, INVALID_FORMAT))?;
        Ok(self
            .couples
            .redeem(&code, user_id, self.clock.now())
            .await?)
    }
}

#[cfg(test)]
mod tests {
    use std::net::IpAddr;

    use super::*;
    use crate::modules::couples::application::test_support::{
        BO, Call, FakeAttempts, FakeCouples, an_with_bo, bo_with_an, clock_at, t0, user,
    };

    type Handler = RedeemInviteHandler<Arc<FakeCouples>, Arc<FakeAttempts>>;

    fn handler(repo: &Arc<FakeCouples>, attempts: &Arc<FakeAttempts>) -> Handler {
        let clock = clock_at(t0());
        RedeemInviteHandler::new(
            repo.clone(),
            AttemptLimiter::new(attempts.clone(), clock.clone()),
            clock,
        )
    }

    fn ip() -> IpAddr {
        "203.0.113.7".parse().expect("valid ip")
    }

    fn command(code: &str) -> RedeemInviteCommand {
        RedeemInviteCommand {
            actor: user(BO),
            code: code.to_owned(),
            client_ip: ip(),
        }
    }

    fn code_error(error: CouplesError) -> Vec<String> {
        match error {
            CouplesError::Validation(mut fields) => fields.remove(CODE_FIELD).unwrap_or_default(),
            other => panic!("expected Validation, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn redeems_a_loosely_typed_code() {
        let repo = FakeCouples::new();
        let attempts = FakeAttempts::new();
        let view = handler(&repo, &attempts)
            .execute(command("meo 7k3-qxd"))
            .await
            .expect("redeem");
        assert_eq!(view, bo_with_an(), "Bo sees An, the code's creator");
        assert_eq!(repo.calls(), [Call::Redeem(BO)]);
        assert_eq!(attempts.recorded(), 2, "one row per account, one per IP");
    }

    #[tokio::test]
    async fn redeem_counts_attempt_before_parsing_code() {
        let repo = FakeCouples::new();
        let attempts = FakeAttempts::new();
        let handler = handler(&repo, &attempts);
        for garbage in ["not a code", "", &"x".repeat(MAX_CODE_INPUT_CHARS + 1)] {
            let error = handler
                .execute(command(garbage))
                .await
                .expect_err("not a code");
            assert_eq!(code_error(error), [INVALID_FORMAT], "{garbage:?}");
        }
        assert_eq!(attempts.recorded(), 6, "each garbage attempt counted");
        assert!(repo.calls().is_empty(), "nothing reached storage");
    }

    #[tokio::test]
    async fn eleventh_attempt_in_an_hour_is_rate_limited() {
        let repo = FakeCouples::new();
        let attempts = FakeAttempts::new();
        let handler = handler(&repo, &attempts);
        for _ in 0..10 {
            let error = handler
                .execute(command("garbage"))
                .await
                .expect_err("not a code");
            assert_eq!(code_error(error), [INVALID_FORMAT]);
        }
        let error = handler
            .execute(command("MEO-7K3QXD"))
            .await
            .expect_err("over the limit");
        assert!(
            matches!(
                error,
                CouplesError::RateLimited {
                    retry_after_secs: 3600
                }
            ),
            "{error:?}"
        );
        assert!(repo.calls().is_empty(), "a valid code is not tried either");
    }

    #[tokio::test]
    async fn already_linked_redeemer_is_already_linked() {
        let linked = FakeCouples::linked(an_with_bo());
        let error = handler(&linked, &FakeAttempts::new())
            .execute(command("MEO-7K3QXD"))
            .await
            .expect_err("already linked");
        assert!(matches!(error, CouplesError::AlreadyLinked), "{error:?}");
    }
}
