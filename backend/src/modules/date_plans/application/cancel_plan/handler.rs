use std::sync::Arc;

use crate::modules::date_plans::application::cancel_plan::CancelPlanCommand;
use crate::modules::date_plans::application::{DatePlansError, PlanEvents};
use crate::modules::date_plans::domain::{CancelOutcome, DatePlanRepository, Phase};
use crate::shared::clock::Clock;

pub struct CancelPlanHandler<R> {
    plans: R,
    events: Arc<dyn PlanEvents>,
    clock: Arc<dyn Clock>,
}

impl<R: DatePlanRepository> CancelPlanHandler<R> {
    pub fn new(plans: R, events: Arc<dyn PlanEvents>, clock: Arc<dyn Clock>) -> Self {
        Self {
            plans,
            events,
            clock,
        }
    }

    /// Either partner of a together plan, or the creator of a surprise
    /// plan, may cancel it. The repository cancels its pending pick and
    /// deletes its locations (P33).
    ///
    /// - `NotFound` for a plan the user may not see.
    /// - Already cancelled (by a user or an unlink): `Ok`, nothing changes
    ///   and nobody is told again (idempotent; the first cancel already
    ///   told the listeners).
    /// - Started: `PlanClosed`.
    ///
    /// Only a cancel that happens in this call tells listeners `cancelled`,
    /// after the commit (P42).
    pub async fn execute(&self, command: CancelPlanCommand) -> Result<(), DatePlansError> {
        let now = self.clock.now();
        let user_id = command.actor.user_id;
        let (plan, _) = self
            .plans
            .get_for_viewer(command.plan_id, user_id)
            .await?
            .ok_or(DatePlansError::NotFound)?;
        match plan.phase(now) {
            Phase::Cancelled => return Ok(()),
            Phase::Past => return Err(DatePlansError::PlanClosed),
            Phase::Upcoming => {}
        }
        match self.plans.cancel(plan.id, user_id, now).await? {
            CancelOutcome::Cancelled => self.events.cancelled(&[plan.id]),
            CancelOutcome::AlreadyCancelled => {}
        }
        Ok(())
    }
}
