use std::sync::Arc;

use crate::modules::date_plans::application::chat::open_plan;
use crate::modules::date_plans::application::withdraw_pick::WithdrawPickCommand;
use crate::modules::date_plans::application::{DatePlansError, PlanEvents};
use crate::modules::date_plans::domain::{DatePlanRepository, Mode};
use crate::shared::clock::Clock;

pub struct WithdrawPickHandler<R> {
    plans: R,
    events: Arc<dyn PlanEvents>,
    clock: Arc<dyn Clock>,
}

impl<R: DatePlanRepository> WithdrawPickHandler<R> {
    pub fn new(plans: R, events: Arc<dyn PlanEvents>, clock: Arc<dyn Clock>) -> Self {
        Self {
            plans,
            events,
            clock,
        }
    }

    /// 1. `NotFound` / `PlanClosed` / `WrongMode` (surprise) as for every
    ///    chat write.
    /// 2. Not counted against the chat limit: each withdrawal needs a
    ///    proposal, which is counted (DECISIONS #41).
    /// 3. Withdraws the pick and adds the user's `pick_withdrawn` line.
    ///    A pick that is not pending in this plan (answered, withdrawn,
    ///    unknown) is `Ok`: nothing changes and nobody is told
    ///    (idempotent). `NotYourTurn` for the partner of a pending pick.
    /// 4. After the commit, and only if something was withdrawn, tells
    ///    listeners the plan `changed` (P42).
    pub async fn execute(&self, command: WithdrawPickCommand) -> Result<(), DatePlansError> {
        let now = self.clock.now();
        let user_id = command.actor.user_id;
        let (plan, _) =
            open_plan(&self.plans, command.plan_id, user_id, Mode::Together, now).await?;
        let withdrawn = self
            .plans
            .withdraw_pick(plan.id, user_id, command.pick_id, now)
            .await?;
        if withdrawn.is_some() {
            self.events.changed(plan.id);
        }
        Ok(())
    }
}
