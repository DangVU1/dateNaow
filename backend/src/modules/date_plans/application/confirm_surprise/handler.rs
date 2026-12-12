use std::sync::Arc;

use crate::modules::auth::application::services::attempt_limiter::{
    AttemptLimiter, DATE_PLAN_CHAT_ACTION, DATE_PLAN_CHAT_PER_USER, LimitKey,
};
use crate::modules::auth::domain::AttemptRepository;
use crate::modules::couples::application::get_my_nickname_for_partner::GetMyNicknameForPartnerHandler;
use crate::modules::couples::domain::CoupleRepository;
use crate::modules::date_plans::application::chat::open_plan;
use crate::modules::date_plans::application::confirm_surprise::ConfirmSurpriseCommand;
use crate::modules::date_plans::application::validation::{self, ContentInput};
use crate::modules::date_plans::application::{
    DatePlansError, PlanDetail, PlanDetails, PlanEvents,
};
use crate::modules::date_plans::domain::{DatePlanRepository, Mode};
use crate::modules::places::application::PlaceCatalog;
use crate::modules::places::domain::PlaceRepository;
use crate::shared::clock::Clock;

pub struct ConfirmSurpriseHandler<R, P, A: AttemptRepository, C> {
    plans: R,
    details: PlanDetails<R, P>,
    nicknames: Arc<GetMyNicknameForPartnerHandler<C>>,
    limiter: AttemptLimiter<A>,
    events: Arc<dyn PlanEvents>,
    clock: Arc<dyn Clock>,
}

impl<R, P, A, C> ConfirmSurpriseHandler<R, P, A, C>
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

    /// 1. `NotFound` for a plan the user may not see (the partner never
    ///    learns a surprise plan exists, P31), `PlanClosed`, `WrongMode` on
    ///    a together plan (its place is chosen in the chat).
    /// 2. Counts one attempt against `date_plan_chat` before the body is
    ///    checked: confirming adds a line (P35 "thêm dòng"). Over the
    ///    limit, `RateLimited`.
    /// 3. Checks the body: exactly one of `place_id` and `custom_name` +
    ///    `custom_address` (`content`: `exactly_one`), the custom place
    ///    like a chat card.
    /// 4. Adds the place line and makes it the confirmed place.
    ///    `PlaceUnavailable` for a hidden or unknown catalogue place,
    ///    `LimitReached` at 300 lines.
    /// 5. After the commit, tells listeners the plan `changed` (P42; only
    ///    the creator can be listening).
    ///
    /// Returns the plan as its creator now sees it.
    pub async fn execute(
        &self,
        command: ConfirmSurpriseCommand,
    ) -> Result<PlanDetail, DatePlansError> {
        let now = self.clock.now();
        let user_id = command.actor.user_id;
        let (plan, viewer) =
            open_plan(&self.plans, command.plan_id, user_id, Mode::Surprise, now).await?;
        let key = LimitKey::user(DATE_PLAN_CHAT_ACTION, user_id, DATE_PLAN_CHAT_PER_USER);
        self.limiter.acquire(&[&[key]]).await?;

        let place = validation::content(&ContentInput {
            place_id: command.place_id,
            custom_name: command.custom_name.as_deref(),
            custom_address: command.custom_address.as_deref(),
            quick_code: None,
        })
        .map_err(DatePlansError::Validation)?;
        let plan = self
            .plans
            .confirm_surprise(plan.id, user_id, &place, now)
            .await?;
        self.events.changed(plan.id);
        self.details
            .build(plan, viewer, user_id, &self.nicknames)
            .await
    }
}
