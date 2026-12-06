use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::modules::date_plans::application::DatePlansError;
use crate::modules::date_plans::application::list_plans::ListPlansQuery;
use crate::modules::date_plans::application::validation::{self, INVALID_CHOICE};
use crate::modules::date_plans::domain::{
    CancelReason, ConfirmedPlace, DatePlanRepository, ListScope, Mode, PlanStatus,
};
use crate::modules::places::application::PlaceCatalog;
use crate::modules::places::domain::PlaceRepository;
use crate::shared::clock::Clock;
use crate::shared::error::FieldErrors;
use crate::shared::pagination::{Page, Paged};

/// One row of the plan list.
///
/// `Debug` is written by hand: only the id, mode, status and cancel
/// reason (P43).
#[derive(Clone, PartialEq, Eq)]
pub struct PlanSummary {
    pub id: Uuid,
    pub mode: Mode,
    pub starts_at: DateTime<Utc>,
    pub outing_budget_vnd: i64,
    pub status: PlanStatus,
    /// Set when cancelled; the same value as the plan detail's (#47).
    pub cancel_reason: Option<CancelReason>,
    /// The confirmed place's name (a catalogue place, hidden or not, or a
    /// place typed in by hand), or `None` before a place is confirmed.
    pub confirmed_place_name: Option<String>,
}

impl fmt::Debug for PlanSummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlanSummary")
            .field("id", &self.id)
            .field("mode", &self.mode)
            .field("status", &self.status)
            .field("cancel_reason", &self.cancel_reason)
            .finish_non_exhaustive()
    }
}

pub struct ListPlansHandler<R, P> {
    plans: R,
    catalog: Arc<PlaceCatalog<P>>,
    clock: Arc<dyn Clock>,
}

impl<R, P> ListPlansHandler<R, P>
where
    R: DatePlanRepository,
    P: PlaceRepository,
{
    pub fn new(plans: R, catalog: Arc<PlaceCatalog<P>>, clock: Arc<dyn Clock>) -> Self {
        Self {
            plans,
            catalog,
            clock,
        }
    }

    /// `upcoming`: active plans that have not started, soonest first.
    /// `past`: everything else (started or cancelled), latest first (P31).
    /// Only plans the user may see. `Validation` for a bad `scope`
    /// (`invalid_choice`) or `page`/`per_page` (`invalid`, `out_of_range`).
    /// Catalogue names are read in one batch for the whole page.
    pub async fn execute(
        &self,
        query: ListPlansQuery,
    ) -> Result<Paged<PlanSummary>, DatePlansError> {
        let mut errors = FieldErrors::new();
        let scope = match query.scope.as_deref() {
            None | Some("upcoming") => Some(ListScope::Upcoming),
            Some("past") => Some(ListScope::Past),
            Some(_) => {
                validation::push(&mut errors, "scope", INVALID_CHOICE);
                None
            }
        };
        let page = match Page::from_query(query.page.as_deref(), query.per_page.as_deref()) {
            Ok(page) => Some(page),
            Err(page_errors) => {
                errors.extend(page_errors);
                None
            }
        };
        let (true, Some(scope), Some(page)) = (errors.is_empty(), scope, page) else {
            return Err(DatePlansError::Validation(errors));
        };

        let (entries, total) = self
            .plans
            .list_for_user(query.actor.user_id, scope, self.clock.now(), page)
            .await?;
        let mut place_ids: Vec<Uuid> = entries
            .iter()
            .filter_map(|entry| match entry.confirmed {
                Some(ConfirmedPlace::Catalogue(id)) => Some(id),
                _ => None,
            })
            .collect();
        place_ids.sort_unstable();
        place_ids.dedup();
        let names: HashMap<Uuid, String> = self
            .catalog
            .by_ids(&place_ids)
            .await?
            .into_iter()
            .map(|place| (place.id, place.fields.name))
            .collect();

        let items = entries
            .into_iter()
            .map(|entry| {
                let confirmed_place_name = match entry.confirmed {
                    Some(ConfirmedPlace::Catalogue(id)) => names.get(&id).cloned(),
                    Some(ConfirmedPlace::Custom(name)) => Some(name),
                    None => None,
                };
                let plan = entry.plan;
                PlanSummary {
                    id: plan.id,
                    mode: plan.mode,
                    starts_at: plan.starts_at,
                    outing_budget_vnd: plan.outing_budget_vnd,
                    status: plan.status,
                    cancel_reason: plan.cancel_reason,
                    confirmed_place_name,
                }
            })
            .collect();
        Ok(Paged::new(items, page, total))
    }
}
