use std::sync::Arc;

use chrono::Duration;

use crate::modules::couples::application::CouplesError;
use crate::modules::couples::application::create_invite::CreateInviteCommand;
use crate::modules::couples::domain::{CoupleRepoError, CoupleRepository, InviteCode, OpenInvite};
use crate::shared::clock::Clock;

/// An invite code lives 24 hours (spec §6.2).
pub const INVITE_LIFETIME: Duration = Duration::hours(24);
/// Tries shared by `CodeCollision` and `ConcurrentReplace` before giving up
/// with a 500 (plan 2, Task 6).
pub const MAX_ATTEMPTS: usize = 3;

/// The tries ran out.
#[derive(Debug, thiserror::Error)]
#[error("could not store a new invite code after {MAX_ATTEMPTS} tries")]
struct RetriesExhausted;

pub struct CreateInviteHandler<R> {
    couples: R,
    clock: Arc<dyn Clock>,
}

impl<R: CoupleRepository> CreateInviteHandler<R> {
    pub fn new(couples: R, clock: Arc<dyn Clock>) -> Self {
        Self { couples, clock }
    }

    /// `AlreadyLinked` when the actor is in a couple; the repository checks
    /// it under the actor's row lock (DECISIONS #27). A code that already
    /// exists, or a concurrent create by the same user, is retried with a
    /// fresh code, up to `MAX_ATTEMPTS` times in total.
    pub async fn execute(&self, command: CreateInviteCommand) -> Result<OpenInvite, CouplesError> {
        let user_id = command.actor.user_id;
        for _ in 0..MAX_ATTEMPTS {
            let code = InviteCode::generate()?;
            let now = self.clock.now();
            match self
                .couples
                .replace_invite(user_id, &code, now, now + INVITE_LIFETIME)
                .await
            {
                Ok(invite) => return Ok(invite),
                Err(CoupleRepoError::CodeCollision | CoupleRepoError::ConcurrentReplace) => {}
                Err(other) => return Err(other.into()),
            }
        }
        Err(CouplesError::internal(RetriesExhausted))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::couples::application::test_support::{
        AN, Call, FakeCouples, an_with_bo, clock_at, t0, user,
    };

    fn command() -> CreateInviteCommand {
        CreateInviteCommand { actor: user(AN) }
    }

    #[tokio::test]
    async fn creates_a_code_valid_for_24_hours() {
        let repo = FakeCouples::new();
        let invite = CreateInviteHandler::new(repo.clone(), clock_at(t0()))
            .execute(command())
            .await
            .expect("create");
        assert_eq!(invite.expires_at, t0() + Duration::hours(24));
        assert!(invite.code.as_str().starts_with("MEO-"));
        assert_eq!(repo.calls(), [Call::ReplaceInvite(AN)]);
    }

    #[tokio::test]
    async fn create_invite_while_linked_is_already_linked() {
        let repo = FakeCouples::linked(an_with_bo());
        let error = CreateInviteHandler::new(repo.clone(), clock_at(t0()))
            .execute(command())
            .await
            .expect_err("linked");
        assert!(matches!(error, CouplesError::AlreadyLinked), "{error:?}");
        assert_eq!(repo.calls(), [Call::ReplaceInvite(AN)], "not retried");
    }

    #[tokio::test]
    async fn create_invite_retries_on_code_collision_then_succeeds() {
        let repo = FakeCouples::new();
        repo.script_replace_errors([
            CoupleRepoError::CodeCollision,
            CoupleRepoError::ConcurrentReplace,
        ]);
        let invite = CreateInviteHandler::new(repo.clone(), clock_at(t0()))
            .execute(command())
            .await
            .expect("third try succeeds");
        assert_eq!(repo.calls().len(), 3);
        assert_eq!(invite.expires_at, t0() + INVITE_LIFETIME);
    }

    #[tokio::test]
    async fn create_invite_gives_up_after_three_tries() {
        let repo = FakeCouples::new();
        repo.script_replace_errors([
            CoupleRepoError::CodeCollision,
            CoupleRepoError::CodeCollision,
            CoupleRepoError::ConcurrentReplace,
            // Never reached.
            CoupleRepoError::CodeCollision,
        ]);
        let error = CreateInviteHandler::new(repo.clone(), clock_at(t0()))
            .execute(command())
            .await
            .expect_err("tries ran out");
        assert!(matches!(error, CouplesError::Internal(_)), "{error:?}");
        assert_eq!(repo.calls().len(), MAX_ATTEMPTS);
    }

    #[tokio::test]
    async fn storage_failure_is_internal_and_not_retried() {
        let repo = FakeCouples::new();
        repo.script_replace_errors([CoupleRepoError::Database("disk full".into())]);
        let error = CreateInviteHandler::new(repo.clone(), clock_at(t0()))
            .execute(command())
            .await
            .expect_err("storage fails");
        assert!(matches!(error, CouplesError::Internal(_)), "{error:?}");
        assert_eq!(repo.calls().len(), 1);
    }
}
