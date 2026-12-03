use std::fmt;

use chrono::{DateTime, Utc};

use crate::shared::actor::Actor;

/// Raw values from the request, validated by the handler.
#[derive(Clone)]
pub struct CreatePlanCommand {
    pub actor: Actor,
    /// `together` or `surprise`.
    pub mode: String,
    pub starts_at: DateTime<Utc>,
    pub outing_budget_vnd: i64,
    /// The creator's own gift budget (P32).
    pub gift_budget_vnd: Option<i64>,
    /// Surprise only: the partner's area (plan 3 Appendix A).
    pub partner_area: Option<String>,
}

/// Written by hand: the time, budgets and area never reach a log (P43).
impl fmt::Debug for CreatePlanCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CreatePlanCommand")
            .field("actor", &self.actor)
            .finish_non_exhaustive()
    }
}
