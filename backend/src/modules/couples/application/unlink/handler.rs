use std::sync::Arc;

use crate::modules::couples::application::unlink::UnlinkCommand;
use crate::modules::couples::application::{CouplesError, DatePlanEvents};
use crate::modules::couples::domain::CoupleRepository;
use crate::shared::clock::Clock;

pub struct UnlinkHandler<R> {
    couples: R,
    clock: Arc<dyn Clock>,
    events: Arc<dyn DatePlanEvents>,
}

impl<R: CoupleRepository> UnlinkHandler<R> {
    pub fn new(couples: R, clock: Arc<dyn Clock>, events: Arc<dyn DatePlanEvents>) -> Self {
        Self {
            couples,
            clock,
            events,
        }
    }

    /// Either partner may unlink. Both get a "refresh" prompt (P25) and the
    /// couple's upcoming date plans are cancelled in the same transaction
    /// (P41); the people watching those plans are told after the commit.
    /// `NotLinked` when the actor has no couple.
    pub async fn execute(&self, command: UnlinkCommand) -> Result<(), CouplesError> {
        let Some(cancelled) = self
            .couples
            .unlink(command.actor.user_id, self.clock.now())
            .await?
        else {
            return Err(CouplesError::NotLinked);
        };
        // The repository has committed: a listener that reloads a plan sees
        // it cancelled.
        if !cancelled.is_empty() {
            self.events.plans_cancelled(&cancelled);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::modules::couples::application::NoopDatePlanEvents;
    use crate::modules::couples::application::test_support::{
        AN, Call, FakeCouples, RecordingDatePlanEvents, an_with_bo, clock_at, t0, user,
    };

    #[tokio::test]
    async fn unlinks_once_then_not_linked() {
        let repo = FakeCouples::linked(an_with_bo());
        let handler =
            UnlinkHandler::new(repo.clone(), clock_at(t0()), Arc::new(NoopDatePlanEvents));
        let command = UnlinkCommand { actor: user(AN) };
        handler.execute(command).await.expect("unlink");
        let error = handler.execute(command).await.expect_err("already single");
        assert!(matches!(error, CouplesError::NotLinked), "{error:?}");
        assert_eq!(repo.calls(), [Call::Unlink(AN), Call::Unlink(AN)]);
    }

    #[tokio::test]
    async fn unlink_notifies_cancelled_plans_after_commit() {
        let plans = [Uuid::from_u128(0x91), Uuid::from_u128(0x92)];
        let repo = FakeCouples::linked(an_with_bo());
        repo.set_cancelled_plans(plans.to_vec());
        let events = RecordingDatePlanEvents::watching(repo.clone());
        let handler = UnlinkHandler::new(repo.clone(), clock_at(t0()), events.clone());

        handler
            .execute(UnlinkCommand { actor: user(AN) })
            .await
            .expect("unlink");

        // One notification with the cancelled plans, sent once the
        // repository's unlink (one transaction) had returned.
        assert_eq!(
            events.notified(),
            [(plans.to_vec(), vec![Call::Unlink(AN)])]
        );
    }

    #[tokio::test]
    async fn unlink_with_no_upcoming_plans_notifies_nothing() {
        let repo = FakeCouples::linked(an_with_bo());
        let events = RecordingDatePlanEvents::watching(repo.clone());
        let handler = UnlinkHandler::new(repo.clone(), clock_at(t0()), events.clone());

        handler
            .execute(UnlinkCommand { actor: user(AN) })
            .await
            .expect("unlink");

        assert!(events.notified().is_empty());
    }

    #[tokio::test]
    async fn unlink_without_couple_is_not_linked_and_notifies_nothing() {
        let repo = FakeCouples::new();
        // Plans the fake would report if the user were linked.
        repo.set_cancelled_plans(vec![Uuid::from_u128(0x91)]);
        let events = RecordingDatePlanEvents::watching(repo.clone());
        let handler = UnlinkHandler::new(repo.clone(), clock_at(t0()), events.clone());

        let error = handler
            .execute(UnlinkCommand { actor: user(AN) })
            .await
            .expect_err("not linked");

        assert!(matches!(error, CouplesError::NotLinked), "{error:?}");
        assert!(events.notified().is_empty());
        assert_eq!(repo.calls(), [Call::Unlink(AN)]);
    }
}
