use std::sync::Arc;

use crate::modules::couples::application::get_my_nickname_for_partner::GetMyNicknameForPartnerHandler;
use crate::modules::couples::domain::CoupleRepository;
use crate::modules::date_plans::application::chat::open_plan;
use crate::modules::date_plans::application::respond_pick::RespondPickCommand;
use crate::modules::date_plans::application::{
    DatePlansError, PlanDetail, PlanDetails, PlanEvents,
};
use crate::modules::date_plans::domain::{DatePlanRepository, Mode};
use crate::modules::places::application::PlaceCatalog;
use crate::modules::places::domain::PlaceRepository;
use crate::shared::clock::Clock;

pub struct RespondPickHandler<R, P, C> {
    plans: R,
    details: PlanDetails<R, P>,
    nicknames: Arc<GetMyNicknameForPartnerHandler<C>>,
    events: Arc<dyn PlanEvents>,
    clock: Arc<dyn Clock>,
}

impl<R, P, C> RespondPickHandler<R, P, C>
where
    R: DatePlanRepository + Clone,
    P: PlaceRepository,
    C: CoupleRepository,
{
    pub fn new(
        plans: R,
        catalog: Arc<PlaceCatalog<P>>,
        nicknames: Arc<GetMyNicknameForPartnerHandler<C>>,
        events: Arc<dyn PlanEvents>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            details: PlanDetails::new(plans.clone(), catalog),
            plans,
            nicknames,
            events,
            clock,
        }
    }

    /// 1. `NotFound` / `PlanClosed` / `WrongMode` (surprise) as for every
    ///    chat write.
    /// 2. Not counted against the chat limit: each answer needs a proposal,
    ///    which is counted (DECISIONS #41).
    /// 3. Answers the pick. `NotFound` when it is not pending in this plan
    ///    (answered, withdrawn, cancelled, unknown); `NotYourTurn` for the
    ///    proposer (only the partner answers, P36); `PlaceUnavailable` when
    ///    accepting a card whose place was hidden since (the pick stays
    ///    pending). Accepting confirms the card; declining keeps an earlier
    ///    confirmation. Either way the system line is the user's.
    /// 4. After the commit, tells listeners the plan `changed` (P42).
    ///
    /// Returns the plan as the user now sees it.
    pub async fn execute(&self, command: RespondPickCommand) -> Result<PlanDetail, DatePlansError> {
        let now = self.clock.now();
        let user_id = command.actor.user_id;
        let (plan, viewer) =
            open_plan(&self.plans, command.plan_id, user_id, Mode::Together, now).await?;
        self.plans
            .respond_pick(plan.id, user_id, command.pick_id, command.accept, now)
            .await?;
        self.events.changed(plan.id);

        // Read again: the answer may have set the confirmed place.
        let (plan, _) = self
            .plans
            .get_for_viewer(plan.id, user_id)
            .await?
            .ok_or(DatePlansError::NotFound)?;
        self.details
            .build(plan, viewer, user_id, &self.nicknames)
            .await
    }
}
