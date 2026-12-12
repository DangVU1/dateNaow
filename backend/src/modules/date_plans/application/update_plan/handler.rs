use std::sync::Arc;

use crate::modules::auth::application::services::attempt_limiter::{
    AttemptLimiter, DATE_PLAN_CHAT_ACTION, DATE_PLAN_CHAT_PER_USER, LimitKey,
};
use crate::modules::auth::domain::AttemptRepository;
use crate::modules::couples::application::get_my_nickname_for_partner::GetMyNicknameForPartnerHandler;
use crate::modules::couples::domain::CoupleRepository;
use crate::modules::date_plans::application::update_plan::UpdatePlanCommand;
use crate::modules::date_plans::application::validation;
use crate::modules::date_plans::application::{
    DatePlansError, PlanDetail, PlanDetails, PlanEvents,
};
use crate::modules::date_plans::domain::{DatePlanRepository, Mode, Phase, PlanChanges};
use crate::modules::places::application::PlaceCatalog;
use crate::modules::places::domain::PlaceRepository;
use crate::shared::clock::Clock;
use crate::shared::error::FieldErrors;

pub struct UpdatePlanHandler<R, P, A: AttemptRepository, C> {
    plans: R,
    details: PlanDetails<R, P>,
    nicknames: Arc<GetMyNicknameForPartnerHandler<C>>,
    limiter: AttemptLimiter<A>,
    events: Arc<dyn PlanEvents>,
    clock: Arc<dyn Clock>,
}

impl<R, P, A, C> UpdatePlanHandler<R, P, A, C>
where
    R: DatePlanRepository + Clone,
    P: PlaceRepository,
    A: AttemptRepository,
    C: CoupleRepository,
{
    pub fn new(
        plans: R,
        catalog: Arc<PlaceCatalog<P>>,
        nicknames: Arc<GetMyNicknameForPartnerHandler<C>>,
        limiter: AttemptLimiter<A>,
        events: Arc<dyn PlanEvents>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            details: PlanDetails::new(plans.clone(), catalog),
            plans,
            nicknames,
            limiter,
            events,
            clock,
        }
    }

    /// 1. Validates the given fields (`starts_at`, `outing_budget_vnd`:
    ///    `out_of_range`; `partner_area`: `invalid_choice`).
    /// 2. `NotFound` for a plan the user may not see; `PlanClosed` for a past
    ///    or cancelled one; `WrongMode` for a partner area on a together
    ///    plan.
    /// 3. A PATCH that would change something counts one attempt against
    ///    the `date_plan_chat` limit (DECISIONS #41): over it, `RateLimited`
    ///    and nothing is written. A PATCH that changes nothing is free.
    /// 4. Writes. On a together plan the repository adds a `time_changed` /
    ///    `budget_changed` line by the user (merged into a line with the same
    ///    code in the trailing run of system lines, by either partner).
    /// 5. After the commit, and only if something changed, tells listeners
    ///    the plan `changed` (P42).
    ///
    /// The "would it change" answer of step 3 is read before the plan's row
    /// lock. Two PATCHes racing on one plan can therefore be counted although
    /// the second ends up changing nothing, or (rarely) not counted although
    /// a concurrent edit made it a change; either way at most one write per
    /// concurrent request, so the bound of #41 holds.
    pub async fn execute(&self, command: UpdatePlanCommand) -> Result<PlanDetail, DatePlansError> {
        let now = self.clock.now();
        let user_id = command.actor.user_id;
        let mut errors = FieldErrors::new();
        let starts_at = command
            .starts_at
            .map(|at| validation::starts_at(at, now, &mut errors));
        let outing = command
            .outing_budget_vnd
            .map(|vnd| validation::outing(vnd, &mut errors));
        let partner_area = command.partner_area.as_ref().map(|area| {
            area.as_deref()
                .map(|name| validation::area(name, "partner_area", &mut errors))
        });
        if !errors.is_empty() {
            return Err(DatePlansError::Validation(errors));
        }
        // No errors: every given value parsed.
        let changes = PlanChanges {
            starts_at: starts_at.flatten(),
            outing_budget: outing.flatten(),
            partner_area: partner_area.map(|area| area.flatten()),
        };

        let (plan, viewer) = self
            .plans
            .get_for_viewer(command.plan_id, user_id)
            .await?
            .ok_or(DatePlansError::NotFound)?;
        if plan.phase(now) != Phase::Upcoming {
            return Err(DatePlansError::PlanClosed);
        }
        if changes.partner_area.is_some() && plan.mode != Mode::Surprise {
            return Err(DatePlansError::WrongMode);
        }
        if changes.would_change(&plan) {
            let key = LimitKey::user(DATE_PLAN_CHAT_ACTION, user_id, DATE_PLAN_CHAT_PER_USER);
            self.limiter.acquire(&[&[key]]).await?;
        }

        let outcome = self
            .plans
            .update(command.plan_id, user_id, &changes, now)
            .await?;
        if outcome.changed {
            self.events.changed(outcome.plan.id);
        }
        self.details
            .build(outcome.plan, viewer, user_id, &self.nicknames)
            .await
    }
}
