use std::sync::Arc;

use crate::modules::date_plans::application::create_plan::CreatePlanCommand;
use crate::modules::date_plans::application::validation::{self, NOT_ALLOWED};
use crate::modules::date_plans::application::{DatePlansError, PlanDetail, PlanDetails};
use crate::modules::date_plans::domain::{DatePlanRepository, Mode, NewDatePlan, Viewer};
use crate::modules::places::application::PlaceCatalog;
use crate::modules::places::domain::PlaceRepository;
use crate::shared::clock::Clock;
use crate::shared::error::FieldErrors;

pub struct CreatePlanHandler<R, P> {
    plans: R,
    details: PlanDetails<R, P>,
    clock: Arc<dyn Clock>,
}

impl<R, P> CreatePlanHandler<R, P>
where
    R: DatePlanRepository + Clone,
    P: PlaceRepository,
{
    pub fn new(plans: R, catalog: Arc<PlaceCatalog<P>>, clock: Arc<dyn Clock>) -> Self {
        Self {
            details: PlanDetails::new(plans.clone(), catalog),
            plans,
            clock,
        }
    }

    /// Validates every field (`mode`: `invalid_choice`; `starts_at`,
    /// `outing_budget_vnd`, `gift_budget_vnd`: `out_of_range`;
    /// `partner_area`: `invalid_choice`, or `not_allowed` on a together
    /// plan), then stores the plan. A together plan needs an active couple
    /// (`NotLinked`); a surprise plan works with or without one (P31).
    /// Nobody else is told: a new plan has no listeners yet.
    pub async fn execute(&self, command: CreatePlanCommand) -> Result<PlanDetail, DatePlansError> {
        let now = self.clock.now();
        let user_id = command.actor.user_id;
        let mut errors = FieldErrors::new();
        let mode = validation::mode(&command.mode, &mut errors);
        let starts_at = validation::starts_at(command.starts_at, now, &mut errors);
        let outing = validation::outing(command.outing_budget_vnd, &mut errors);
        let gift = match command.gift_budget_vnd {
            None => Some(None),
            Some(vnd) => validation::gift(vnd, "gift_budget_vnd", &mut errors).map(Some),
        };
        let partner_area = match (mode, command.partner_area.as_deref()) {
            (_, None) => Some(None),
            (Some(Mode::Together), Some(_)) => {
                validation::push(&mut errors, "partner_area", NOT_ALLOWED);
                None
            }
            (_, Some(name)) => validation::area(name, "partner_area", &mut errors).map(Some),
        };
        let (true, Some(mode), Some(starts_at), Some(outing), Some(gift), Some(partner_area)) = (
            errors.is_empty(),
            mode,
            starts_at,
            outing,
            gift,
            partner_area,
        ) else {
            return Err(DatePlansError::Validation(errors));
        };

        let plan = self
            .plans
            .create(
                &NewDatePlan {
                    creator_id: user_id,
                    mode,
                    starts_at,
                    outing_budget: outing,
                    partner_area,
                    gift_budget: gift,
                },
                now,
            )
            .await?;
        self.details.build(plan, Viewer::Creator, user_id).await
    }
}
