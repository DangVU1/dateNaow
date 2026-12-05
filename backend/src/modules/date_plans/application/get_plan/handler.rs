use std::sync::Arc;

use crate::modules::couples::application::get_my_nickname_for_partner::GetMyNicknameForPartnerHandler;
use crate::modules::couples::domain::CoupleRepository;
use crate::modules::date_plans::application::get_plan::GetPlanQuery;
use crate::modules::date_plans::application::{DatePlansError, PlanDetail, PlanDetails};
use crate::modules::date_plans::domain::DatePlanRepository;
use crate::modules::places::application::PlaceCatalog;
use crate::modules::places::domain::PlaceRepository;

/// Generic over the date plan (`R`), place (`P`) and couple (`C`)
/// repositories; the viewer's nickname for the partner is read through
/// `GetMyNicknameForPartnerHandler` of `couples` (P44: no new trait between
/// modules).
pub struct GetPlanHandler<R, P, C> {
    plans: R,
    details: PlanDetails<R, P>,
    nicknames: Arc<GetMyNicknameForPartnerHandler<C>>,
}

impl<R, P, C> GetPlanHandler<R, P, C>
where
    R: DatePlanRepository + Clone,
    P: PlaceRepository,
    C: CoupleRepository,
{
    pub fn new(
        plans: R,
        catalog: Arc<PlaceCatalog<P>>,
        nicknames: Arc<GetMyNicknameForPartnerHandler<C>>,
    ) -> Self {
        Self {
            details: PlanDetails::new(plans.clone(), catalog),
            plans,
            nicknames,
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
        self.details
            .build(plan, viewer, user_id, &self.nicknames)
            .await
    }
}
