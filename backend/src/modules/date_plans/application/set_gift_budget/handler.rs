use std::sync::Arc;

use crate::modules::date_plans::application::DatePlansError;
use crate::modules::date_plans::application::set_gift_budget::SetGiftBudgetCommand;
use crate::modules::date_plans::application::validation;
use crate::modules::date_plans::domain::{DatePlanRepository, Phase};
use crate::shared::clock::Clock;
use crate::shared::error::FieldErrors;

pub struct SetGiftBudgetHandler<R> {
    plans: R,
    clock: Arc<dyn Clock>,
}

impl<R: DatePlanRepository> SetGiftBudgetHandler<R> {
    pub fn new(plans: R, clock: Arc<dyn Clock>) -> Self {
        Self { plans, clock }
    }

    /// Stores (`Some`: 0 - 100 000 000 VND, else `amount_vnd`:
    /// `out_of_range`) or deletes (`None`) the user's own gift budget of an
    /// upcoming plan they may see, and returns what is now stored.
    /// `NotFound` / `PlanClosed` as for every write. Tells nobody: it is
    /// private (P42).
    pub async fn execute(
        &self,
        command: SetGiftBudgetCommand,
    ) -> Result<Option<i64>, DatePlansError> {
        let now = self.clock.now();
        let user_id = command.actor.user_id;
        let budget = match command.amount_vnd {
            None => None,
            Some(vnd) => {
                let mut errors = FieldErrors::new();
                match validation::gift(vnd, "amount_vnd", &mut errors) {
                    Some(budget) => Some(budget),
                    None => return Err(DatePlansError::Validation(errors)),
                }
            }
        };
        let (plan, _) = self
            .plans
            .get_for_viewer(command.plan_id, user_id)
            .await?
            .ok_or(DatePlansError::NotFound)?;
        if plan.phase(now) != Phase::Upcoming {
            return Err(DatePlansError::PlanClosed);
        }
        self.plans
            .set_gift_budget(plan.id, user_id, budget, now)
            .await?;
        Ok(budget.map(|budget| budget.vnd()))
    }
}
