use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::modules::date_plans::application::DatePlansError;
use crate::modules::date_plans::domain::{DatePlanRepository, GiftPlan};

pub struct ListGiftPlansHandler<R> {
    plans: R,
}

impl<R: DatePlanRepository> ListGiftPlansHandler<R> {
    pub fn new(plans: R) -> Self {
        Self { plans }
    }

    /// Active plans that start after `now` and that `user_id` may see
    /// (P31: the partner's surprise plan never), soonest first, each with
    /// `user_id`'s own gift budget only (P32). `user_id` must come from the
    /// authenticated actor.
    pub async fn execute(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Vec<GiftPlan>, DatePlansError> {
        Ok(self.plans.gift_plans_for_user(user_id, now).await?)
    }
}
