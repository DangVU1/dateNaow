use std::sync::Arc;

use crate::modules::couples::domain::CoupleRepository;
use crate::modules::date_plans::application::set_gift_budget::{
    SetGiftBudgetCommand, SetGiftBudgetHandler,
};
use crate::modules::date_plans::domain::DatePlanRepository;
use crate::modules::gifts::application::GiftsError;
use crate::modules::gifts::application::occasion_context::{
    OccasionContextBuilder, WRITE_ATTEMPTS, parse_occasion,
};
use crate::modules::gifts::application::set_occasion_budget::SetOccasionBudgetCommand;
use crate::modules::gifts::domain::{GiftOccasionRepoError, GiftOccasionRepository, MAX_PRICE_VND};
use crate::modules::partner_notes::domain::PartnerNoteRepository;

pub struct SetOccasionBudgetHandler<N, C, D, O> {
    context: OccasionContextBuilder<N, C, D, O>,
    plan_budget: Arc<SetGiftBudgetHandler<D>>,
}

impl<N, C, D, O> SetOccasionBudgetHandler<N, C, D, O>
where
    N: PartnerNoteRepository,
    C: CoupleRepository,
    D: DatePlanRepository,
    O: GiftOccasionRepository,
{
    pub fn new(
        context: OccasionContextBuilder<N, C, D, O>,
        plan_budget: Arc<SetGiftBudgetHandler<D>>,
    ) -> Self {
        Self {
            context,
            plan_budget,
        }
    }

    /// `Validation` for a key that cannot be read (`occasion`: `invalid`)
    /// or an amount outside 0 - 100 000 000 (`amount_vnd`:
    /// `out_of_range`, as P32); `NotFound` / `PlanClosed` for an occasion
    /// the user does not have (module doc of `occasion_context`). Returns
    /// what is now stored.
    pub async fn execute(
        &self,
        command: SetOccasionBudgetCommand,
    ) -> Result<Option<i64>, GiftsError> {
        let key = parse_occasion(&command.occasion);
        let amount_ok = command
            .amount_vnd
            .is_none_or(|vnd| (0..=MAX_PRICE_VND).contains(&vnd));
        let key = match (key, amount_ok) {
            (Ok(key), true) => key,
            (Ok(_), false) => return Err(GiftsError::field("amount_vnd", "out_of_range")),
            (Err(GiftsError::Validation(mut fields)), ok) => {
                if !ok {
                    fields.insert("amount_vnd".to_owned(), vec!["out_of_range".to_owned()]);
                }
                return Err(GiftsError::Validation(fields));
            }
            (Err(other), _) => return Err(other),
        };
        let actor = command.actor;
        let mut attempt = 0;
        loop {
            attempt += 1;
            let context = self.context.build(actor, key, self.context.now()).await?;
            if let Some(plan) = &context.plan {
                // Silent on purpose: no `PlanEvents` (P42, P63).
                return Ok(self
                    .plan_budget
                    .execute(SetGiftBudgetCommand {
                        actor,
                        plan_id: plan.plan_id,
                        amount_vnd: command.amount_vnd,
                    })
                    .await?);
            }
            match self
                .context
                .occasions()
                .set_budget(
                    actor.user_id,
                    context.couple_id,
                    &context.key,
                    command.amount_vnd,
                )
                .await
            {
                Err(GiftOccasionRepoError::CoupleChanged) if attempt < WRITE_ATTEMPTS => {}
                result => {
                    result?;
                    return Ok(command.amount_vnd);
                }
            }
        }
    }
}
