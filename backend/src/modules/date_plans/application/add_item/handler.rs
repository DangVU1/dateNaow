use std::sync::Arc;

use crate::modules::auth::application::services::attempt_limiter::{
    AttemptLimiter, DATE_PLAN_CHAT_ACTION, DATE_PLAN_CHAT_PER_USER, LimitKey,
};
use crate::modules::auth::domain::AttemptRepository;
use crate::modules::date_plans::application::add_item::AddItemCommand;
use crate::modules::date_plans::application::chat::open_plan;
use crate::modules::date_plans::application::validation::{self, ContentInput};
use crate::modules::date_plans::application::{DatePlansError, ItemView, PlanDetails, PlanEvents};
use crate::modules::date_plans::domain::{DatePlanRepository, Mode};
use crate::modules::places::application::PlaceCatalog;
use crate::modules::places::domain::PlaceRepository;
use crate::shared::clock::Clock;

pub struct AddItemHandler<R, P, A: AttemptRepository> {
    plans: R,
    details: PlanDetails<R, P>,
    limiter: AttemptLimiter<A>,
    events: Arc<dyn PlanEvents>,
    clock: Arc<dyn Clock>,
}

impl<R, P, A> AddItemHandler<R, P, A>
where
    R: DatePlanRepository + Clone,
    P: PlaceRepository,
    A: AttemptRepository,
{
    pub fn new(
        plans: R,
        catalog: Arc<PlaceCatalog<P>>,
        limiter: AttemptLimiter<A>,
        events: Arc<dyn PlanEvents>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            details: PlanDetails::new(plans.clone(), catalog),
            plans,
            limiter,
            events,
            clock,
        }
    }

    /// 1. `NotFound` for a plan the user may not see (P31), `PlanClosed`
    ///    once it has started or was cancelled, `WrongMode` on a surprise
    ///    plan (no chat, P36).
    /// 2. Counts one attempt against `date_plan_chat` (60 per 10 minutes
    ///    per person, P35, P44) **before** the body is checked, so a body
    ///    refused here (422) counts too; a malformed body (400) is refused
    ///    by the HTTP layer before this runs. Over the limit, `RateLimited`.
    /// 3. Checks the body (`validation::content`).
    /// 4. Adds the line as the user's. `PlaceUnavailable` for a hidden or
    ///    unknown catalogue place, `LimitReached` at 300 lines.
    /// 5. After the commit, tells listeners the plan `changed` (P42).
    ///
    /// Returns the line as its author sees it.
    pub async fn execute(&self, command: AddItemCommand) -> Result<ItemView, DatePlansError> {
        let now = self.clock.now();
        let user_id = command.actor.user_id;
        let (plan, _) =
            open_plan(&self.plans, command.plan_id, user_id, Mode::Together, now).await?;
        let key = LimitKey::user(DATE_PLAN_CHAT_ACTION, user_id, DATE_PLAN_CHAT_PER_USER);
        self.limiter.acquire(&[&[key]]).await?;

        let content = validation::content(&ContentInput {
            place_id: command.place_id,
            custom_name: command.custom_name.as_deref(),
            custom_address: command.custom_address.as_deref(),
            quick_code: command.quick_code.as_deref(),
        })
        .map_err(DatePlansError::Validation)?;
        let item = self.plans.add_item(plan.id, user_id, &content, now).await?;
        self.events.changed(plan.id);
        self.details.item(item, user_id).await
    }
}
