use std::collections::HashMap;

use crate::modules::couples::domain::CoupleRepository;
use crate::modules::date_plans::domain::DatePlanRepository;
use crate::modules::gifts::application::GiftsError;
use crate::modules::gifts::application::list_occasions::{
    CalendarKind, ListOccasionsQuery, OccasionItem,
};
use crate::modules::gifts::application::occasion_context::OccasionContextBuilder;
use crate::modules::gifts::domain::{GiftOccasionRepository, OccasionKey};
use crate::modules::partner_notes::domain::PartnerNoteRepository;

pub struct ListOccasionsHandler<N, C, D, O> {
    context: OccasionContextBuilder<N, C, D, O>,
}

impl<N, C, D, O> ListOccasionsHandler<N, C, D, O>
where
    N: PartnerNoteRepository,
    C: CoupleRepository,
    D: DatePlanRepository,
    O: GiftOccasionRepository,
{
    pub fn new(context: OccasionContextBuilder<N, C, D, O>) -> Self {
        Self { context }
    }

    /// Sorted by date, then key. Reads only the actor's own notes, couple,
    /// visible plans and occasion states; writes nothing.
    pub async fn execute(
        &self,
        query: ListOccasionsQuery,
    ) -> Result<Vec<OccasionItem>, GiftsError> {
        let now = self.context.now();
        let calendar = self.context.calendar(query.actor, now).await?;
        let keys: Vec<OccasionKey> = calendar.occasions.iter().map(|o| o.key).collect();
        let budgets: HashMap<OccasionKey, Option<i64>> = self
            .context
            .occasions()
            .state(query.actor.user_id, &keys)
            .await?
            .into_iter()
            .map(|state| (state.key, state.budget_vnd))
            .collect();
        // `calendar::upcoming` lists only holidays, birthdays and
        // anniversaries, so `CalendarKind::of` never skips one.
        Ok(calendar
            .occasions
            .iter()
            .filter_map(|occasion| Some((occasion, CalendarKind::of(occasion.kind)?)))
            .map(|(occasion, kind)| OccasionItem {
                key: occasion.key,
                kind,
                date: occasion.date,
                days_left: (occasion.date - calendar.today).num_days(),
                my_budget_vnd: match calendar.plan_on(occasion) {
                    Some(plan) => plan.my_gift_budget_vnd,
                    None => budgets.get(&occasion.key).copied().flatten(),
                },
            })
            .collect())
    }
}
