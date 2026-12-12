use std::collections::HashMap;
use std::sync::Arc;

use uuid::Uuid;

use crate::modules::auth::application::services::attempt_limiter::{
    AttemptLimiter, DATE_PLAN_SUGGEST_ACTION, DATE_PLAN_SUGGEST_PER_USER, LimitKey,
};
use crate::modules::auth::domain::AttemptRepository;
use crate::modules::date_plans::application::DatePlansError;
use crate::modules::date_plans::application::get_suggestions::GetSuggestionsQuery;
use crate::modules::date_plans::domain::{
    Areas, DatePlan, DatePlanRepository, Mode, Phase, UserLocation,
};
use crate::modules::partner_notes::application::get_partner_tags::{
    GetPartnerTagsHandler, GetPartnerTagsQuery,
};
use crate::modules::partner_notes::domain::PartnerNoteRepository;
use crate::modules::places::application::PlaceCatalog;
use crate::modules::places::domain::{
    GeoPoint, Place, PlaceRepository, RecommendInput, Weights, midpoint, recommend,
};
use crate::modules::text_analysis::domain::{KeywordRepository, UnrecognizedRepository};
use crate::shared::clock::Clock;
use crate::shared::time::VN_OFFSET;

/// The suggested places, best first (at most `MAX_RESULTS`). Visible
/// catalogue places only; how they were scored stays inside the use case.
pub type Suggestions = Vec<Place>;

/// Generic over the date plan (`R`), place (`P`), attempt (`A`) and partner
/// note (`N`) repositories, and the keyword dictionary (`K`, `U`) behind
/// `GetPartnerTagsHandler` (P44: no new trait between modules).
pub struct GetSuggestionsHandler<R, P, A: AttemptRepository, N, K, U> {
    plans: R,
    catalog: Arc<PlaceCatalog<P>>,
    tags: Arc<GetPartnerTagsHandler<N, K, U>>,
    limiter: AttemptLimiter<A>,
    weights: Weights,
    clock: Arc<dyn Clock>,
}

impl<R, P, A, N, K, U> GetSuggestionsHandler<R, P, A, N, K, U>
where
    R: DatePlanRepository,
    P: PlaceRepository,
    A: AttemptRepository,
    N: PartnerNoteRepository,
    K: KeywordRepository,
    U: UnrecognizedRepository,
{
    pub fn new(
        plans: R,
        catalog: Arc<PlaceCatalog<P>>,
        tags: Arc<GetPartnerTagsHandler<N, K, U>>,
        limiter: AttemptLimiter<A>,
        weights: Weights,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            plans,
            catalog,
            tags,
            limiter,
            weights,
            clock,
        }
    }

    /// 1. `NotFound` for a plan the user may not see (P31).
    /// 2. `PlanClosed` once it has started or was cancelled: suggestions are
    ///    for choosing a place, which only an upcoming plan allows.
    /// 3. Counts one attempt against `date_plan_suggest` (30 per 10 minutes
    ///    per person, P33, P44): over it, `RateLimited`.
    /// 4. The origin (§7.1 step 1, P34): a together plan uses the user's own
    ///    location and the partner's if they shared one; a surprise plan
    ///    (seen by its creator only) uses the creator's location and the
    ///    centre of the partner's area if one was chosen. The origin is the
    ///    average of those points. No own location: `LocationRequired`.
    /// 5. Liked and disliked tags from the **user's own** "Về người ấy"
    ///    notes, never the partner's (spec §7.1).
    /// 6. Ranks the visible places with `recommend` at the plan's start time
    ///    in Vietnam time, with the configured weights.
    ///
    /// Tells nobody (P42) and logs nothing about locations or scores (P43).
    pub async fn execute(&self, query: GetSuggestionsQuery) -> Result<Suggestions, DatePlansError> {
        let now = self.clock.now();
        let user_id = query.actor.user_id;
        let (plan, _) = self
            .plans
            .get_for_viewer(query.plan_id, user_id)
            .await?
            .ok_or(DatePlansError::NotFound)?;
        if plan.phase(now) != Phase::Upcoming {
            return Err(DatePlansError::PlanClosed);
        }
        let key = LimitKey::user(
            DATE_PLAN_SUGGEST_ACTION,
            user_id,
            DATE_PLAN_SUGGEST_PER_USER,
        );
        self.limiter.acquire(&[&[key]]).await?;

        let locations = self.plans.locations(plan.id).await?;
        let origin = origin(&plan, user_id, &locations)?;
        let tags = self
            .tags
            .execute(GetPartnerTagsQuery { author_id: user_id })
            .await?;
        let places = self.catalog.visible_places().await?;

        let input = RecommendInput {
            origin,
            outing_budget_vnd: plan.outing_budget_vnd,
            starts_at_local: plan.starts_at.with_timezone(&VN_OFFSET).naive_local(),
            liked_tags: &tags.liked,
            disliked_tags: &tags.disliked,
            weights: self.weights,
        };
        let ranked = recommend(&places, &input);
        let mut by_id: HashMap<Uuid, Place> =
            places.into_iter().map(|place| (place.id, place)).collect();
        Ok(ranked
            .iter()
            .filter_map(|ranked| by_id.remove(&ranked.place_id))
            .collect())
    }
}

/// The point suggestions are ranked around (§7.1 step 1, P34). The caller
/// has checked that `viewer_id` may see `plan`, so on a surprise plan the
/// viewer is its creator.
fn origin(
    plan: &DatePlan,
    viewer_id: Uuid,
    locations: &[UserLocation],
) -> Result<GeoPoint, DatePlansError> {
    let own = locations
        .iter()
        .find(|stored| stored.user_id == viewer_id)
        .ok_or(DatePlansError::LocationRequired)?
        .location
        .point();
    let other = match plan.mode {
        // A together plan has two people, so any other location is the
        // partner's.
        Mode::Together => locations
            .iter()
            .find(|stored| stored.user_id != viewer_id)
            .map(|stored| stored.location.point()),
        // The creator chose the partner's area; nobody else's location
        // counts.
        Mode::Surprise => plan.partner_area.as_deref().and_then(Areas::centre),
    };
    let points: Vec<GeoPoint> = std::iter::once(own).chain(other).collect();
    midpoint(&points).ok_or(DatePlansError::LocationRequired)
}
