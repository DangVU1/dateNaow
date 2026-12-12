use std::sync::Arc;

use crate::modules::date_plans::application::DatePlansError;
use crate::modules::date_plans::application::watch_plan::WatchPlanQuery;
use crate::modules::date_plans::domain::{DatePlanRepository, Phase};
use crate::shared::clock::Clock;

pub struct WatchPlanHandler<R> {
    plans: R,
    clock: Arc<dyn Clock>,
}

impl<R: DatePlanRepository> WatchPlanHandler<R> {
    pub fn new(plans: R, clock: Arc<dyn Clock>) -> Self {
        Self { plans, clock }
    }

    /// `Ok` when the user may see the plan (P31, the same check as reading
    /// it) and it is upcoming: only an upcoming plan changes.
    ///
    /// - `NotFound` for a plan the user may not see (a surprise plan of the
    ///   partner, someone else's plan, no such id).
    /// - `PlanClosed` for a past or cancelled plan.
    ///
    /// The WebSocket answers both with the same close code (`4404`), so a
    /// socket never tells a hidden plan from a missing one.
    pub async fn execute(&self, query: WatchPlanQuery) -> Result<(), DatePlansError> {
        let (plan, _) = self
            .plans
            .get_for_viewer(query.plan_id, query.actor.user_id)
            .await?
            .ok_or(DatePlansError::NotFound)?;
        match plan.phase(self.clock.now()) {
            Phase::Upcoming => Ok(()),
            Phase::Past | Phase::Cancelled => Err(DatePlansError::PlanClosed),
        }
    }
}
