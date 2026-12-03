use std::sync::Arc;

use crate::modules::auth::application::services::attempt_limiter::{
    AttemptLimiter, DATE_PLAN_LOCATION_ACTION, DATE_PLAN_LOCATION_PER_USER_PLAN, LimitKey,
};
use crate::modules::auth::domain::AttemptRepository;
use crate::modules::date_plans::application::DatePlansError;
use crate::modules::date_plans::application::set_location::SetLocationCommand;
use crate::modules::date_plans::application::validation::{self, INVALID_CHOICE, LocationInput};
use crate::modules::date_plans::domain::{DatePlanRepository, Phase, PlanLocation};
use crate::shared::clock::Clock;
use crate::shared::error::FieldErrors;

pub struct SetLocationHandler<R, A: AttemptRepository> {
    plans: R,
    limiter: AttemptLimiter<A>,
    clock: Arc<dyn Clock>,
}

impl<R, A> SetLocationHandler<R, A>
where
    R: DatePlanRepository,
    A: AttemptRepository,
{
    pub fn new(plans: R, limiter: AttemptLimiter<A>, clock: Arc<dyn Clock>) -> Self {
        Self {
            plans,
            limiter,
            clock,
        }
    }

    /// 1. Validates the body (`location`: `exactly_one`; `lat`, `lng`:
    ///    `required`, `out_of_range`; `area`: `invalid_choice`).
    /// 2. `NotFound` / `PlanClosed` as for every write.
    /// 3. Counts one attempt against `date_plan_location` (10 per hour per
    ///    person and plan, P33, P44): over it, `RateLimited` and nothing is
    ///    stored. The key holds the two ids only, never the location.
    /// 4. Replaces the user's one location for the plan: a GPS point rounded
    ///    to two decimals, or the area's centre (P33).
    ///
    /// Tells nobody (P42): the partner only learns the flag
    /// `partner_location_set` when they load the plan.
    pub async fn execute(&self, command: SetLocationCommand) -> Result<(), DatePlansError> {
        let now = self.clock.now();
        let user_id = command.actor.user_id;
        let mut errors = FieldErrors::new();
        let input = validation::location(
            command.lat,
            command.lng,
            command.area.as_deref(),
            &mut errors,
        );
        let location = match input {
            Some(LocationInput::Point(point)) => PlanLocation::gps(point),
            // `validation::location` only returns listed areas.
            Some(LocationInput::Area(area)) => PlanLocation::area(area.name())
                .ok_or_else(|| DatePlansError::field("area", INVALID_CHOICE))?,
            None => return Err(DatePlansError::Validation(errors)),
        };

        let (plan, _) = self
            .plans
            .get_for_viewer(command.plan_id, user_id)
            .await?
            .ok_or(DatePlansError::NotFound)?;
        if plan.phase(now) != Phase::Upcoming {
            return Err(DatePlansError::PlanClosed);
        }
        let key = LimitKey::user_plan(
            DATE_PLAN_LOCATION_ACTION,
            user_id,
            plan.id,
            DATE_PLAN_LOCATION_PER_USER_PLAN,
        );
        self.limiter.acquire(&[&[key]]).await?;
        self.plans
            .upsert_location(plan.id, user_id, &location, now)
            .await?;
        Ok(())
    }
}
