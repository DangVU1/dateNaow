use std::fmt;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::shared::actor::Actor;

/// Raw values from the request; `None` keeps the stored value.
#[derive(Clone)]
pub struct UpdatePlanCommand {
    pub actor: Actor,
    pub plan_id: Uuid,
    pub starts_at: Option<DateTime<Utc>>,
    pub outing_budget_vnd: Option<i64>,
    /// `Some(None)` clears the area (surprise only).
    pub partner_area: Option<Option<String>>,
}

/// Written by hand: only which fields are set (P43).
impl fmt::Debug for UpdatePlanCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UpdatePlanCommand")
            .field("actor", &self.actor)
            .field("plan_id", &self.plan_id)
            .field("starts_at", &self.starts_at.is_some())
            .field("outing_budget_vnd", &self.outing_budget_vnd.is_some())
            .field("partner_area", &self.partner_area.is_some())
            .finish()
    }
}
