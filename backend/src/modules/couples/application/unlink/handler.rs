use std::sync::Arc;

use crate::modules::couples::application::CouplesError;
use crate::modules::couples::application::unlink::UnlinkCommand;
use crate::modules::couples::domain::CoupleRepository;
use crate::shared::clock::Clock;

pub struct UnlinkHandler<R> {
    couples: R,
    clock: Arc<dyn Clock>,
}

impl<R: CoupleRepository> UnlinkHandler<R> {
    pub fn new(couples: R, clock: Arc<dyn Clock>) -> Self {
        Self { couples, clock }
    }

    /// Either partner may unlink. Both get a "refresh" prompt (P25).
    /// `NotLinked` when the actor has no couple.
    pub async fn execute(&self, command: UnlinkCommand) -> Result<(), CouplesError> {
        if self
            .couples
            .unlink(command.actor.user_id, self.clock.now())
            .await?
        {
            Ok(())
        } else {
            Err(CouplesError::NotLinked)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::couples::application::test_support::{
        AN, Call, FakeCouples, an_with_bo, clock_at, t0, user,
    };

    #[tokio::test]
    async fn unlinks_once_then_not_linked() {
        let repo = FakeCouples::linked(an_with_bo());
        let handler = UnlinkHandler::new(repo.clone(), clock_at(t0()));
        let command = UnlinkCommand { actor: user(AN) };
        handler.execute(command).await.expect("unlink");
        let error = handler.execute(command).await.expect_err("already single");
        assert!(matches!(error, CouplesError::NotLinked), "{error:?}");
        assert_eq!(repo.calls(), [Call::Unlink(AN), Call::Unlink(AN)]);
    }
}
