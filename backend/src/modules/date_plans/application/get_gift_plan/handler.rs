use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::modules::date_plans::application::DatePlansError;
use crate::modules::date_plans::domain::{DatePlanRepository, GiftPlan, Phase};

pub struct GetGiftPlanHandler<R> {
    plans: R,
}

impl<R: DatePlanRepository> GetGiftPlanHandler<R> {
    pub fn new(plans: R) -> Self {
        Self { plans }
    }

    /// `None` when `user_id` may not see the plan (P31: a stranger, or the
    /// partner on a surprise plan), exactly like a plan that does not
    /// exist: the caller answers 404 for both. A visible plan comes back
    /// whatever its phase (past and cancelled included) with that phase at
    /// `now`, so the caller can answer 409 `plan_closed`. The budget is
    /// `user_id`'s own (P32). `user_id` must come from the authenticated
    /// actor.
    pub async fn execute(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Option<(GiftPlan, Phase)>, DatePlansError> {
        Ok(self
            .plans
            .gift_plan_for_user(plan_id, user_id)
            .await?
            .map(|plan| {
                let phase = plan.phase(now);
                (plan, phase)
            }))
    }
}
