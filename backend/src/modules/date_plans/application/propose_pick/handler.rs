use std::sync::Arc;

use crate::modules::auth::application::services::attempt_limiter::{
    AttemptLimiter, DATE_PLAN_CHAT_ACTION, DATE_PLAN_CHAT_PER_USER, LimitKey,
};
use crate::modules::auth::domain::AttemptRepository;
use crate::modules::date_plans::application::chat::open_plan;
use crate::modules::date_plans::application::propose_pick::ProposePickCommand;
use crate::modules::date_plans::application::{DatePlansError, PendingPickView, PlanEvents};
use crate::modules::date_plans::domain::{DatePlanRepository, Mode};
use crate::shared::clock::Clock;

pub struct ProposePickHandler<R, A: AttemptRepository> {
    plans: R,
    limiter: AttemptLimiter<A>,
    events: Arc<dyn PlanEvents>,
    clock: Arc<dyn Clock>,
}

impl<R, A> ProposePickHandler<R, A>
where
    R: DatePlanRepository,
    A: AttemptRepository,
{
    pub fn new(
        plans: R,
        limiter: AttemptLimiter<A>,
        events: Arc<dyn PlanEvents>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            plans,
            limiter,
            events,
            clock,
        }
    }

    /// 1. `NotFound` / `PlanClosed` / `WrongMode` (surprise) as for every
    ///    chat write.
    /// 2. Counts one attempt against `date_plan_chat` (P35, P44) before the
    ///    line is checked: over the limit, `RateLimited`.
    /// 3. Stores the pick as pending. `PickPending` when one is pending
    ///    (also when both partners press "Chọn" at once: the unique index
    ///    decides), `Validation` `item_id: invalid` for a line that is not a
    ///    place card of this plan, `PlaceUnavailable` for a card whose place
    ///    was hidden.
    /// 4. After the commit, tells listeners the plan `changed` (P42).
    pub async fn execute(
        &self,
        command: ProposePickCommand,
    ) -> Result<PendingPickView, DatePlansError> {
        let now = self.clock.now();
        let user_id = command.actor.user_id;
        let (plan, _) =
            open_plan(&self.plans, command.plan_id, user_id, Mode::Together, now).await?;
        let key = LimitKey::user(DATE_PLAN_CHAT_ACTION, user_id, DATE_PLAN_CHAT_PER_USER);
        self.limiter.acquire(&[&[key]]).await?;

        let pick = self
            .plans
            .propose_pick(plan.id, user_id, command.item_id, now)
            .await?;
        self.events.changed(plan.id);
        Ok(PendingPickView::of(&pick, user_id))
    }
}
