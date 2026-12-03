use std::sync::Arc;

use crate::modules::date_plans::application::get_plan::GetPlanQuery;
use crate::modules::date_plans::application::{DatePlansError, PlanDetail, PlanDetails};
use crate::modules::date_plans::domain::DatePlanRepository;
use crate::modules::places::application::PlaceCatalog;
use crate::modules::places::domain::PlaceRepository;

pub struct GetPlanHandler<R, P> {
    plans: R,
    details: PlanDetails<R, P>,
}

impl<R, P> GetPlanHandler<R, P>
where
    R: DatePlanRepository + Clone,
    P: PlaceRepository,
{
    pub fn new(plans: R, catalog: Arc<PlaceCatalog<P>>) -> Self {
        Self {
            details: PlanDetails::new(plans.clone(), catalog),
            plans,
        }
    }

    /// `NotFound` for a plan the user may not see (P31). Past and cancelled
    /// plans stay readable as history.
    pub async fn execute(&self, query: GetPlanQuery) -> Result<PlanDetail, DatePlansError> {
        let user_id = query.actor.user_id;
        let (plan, viewer) = self
            .plans
            .get_for_viewer(query.plan_id, user_id)
            .await?
            .ok_or(DatePlansError::NotFound)?;
        self.details.build(plan, viewer, user_id).await
    }
}
