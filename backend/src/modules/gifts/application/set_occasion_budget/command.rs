use std::fmt;

use crate::shared::actor::Actor;

#[derive(Clone)]
pub struct SetOccasionBudgetCommand {
    pub actor: Actor,
    /// The occasion key as sent in the body.
    pub occasion: String,
    /// `None` deletes the budget.
    pub amount_vnd: Option<i64>,
}

/// Written by hand: neither the key (maybe a birthday) nor the amount
/// reaches a log (P63).
impl fmt::Debug for SetOccasionBudgetCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SetOccasionBudgetCommand")
            .field("actor", &self.actor)
            .finish_non_exhaustive()
    }
}
