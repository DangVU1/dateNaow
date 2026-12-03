use std::fmt;

use uuid::Uuid;

use crate::shared::actor::Actor;

#[derive(Clone, Copy)]
pub struct SetGiftBudgetCommand {
    pub actor: Actor,
    pub plan_id: Uuid,
    /// `None` deletes the budget.
    pub amount_vnd: Option<i64>,
}

/// Written by hand: the amount never reaches a log (P43).
impl fmt::Debug for SetGiftBudgetCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SetGiftBudgetCommand")
            .field("actor", &self.actor)
            .field("plan_id", &self.plan_id)
            .finish_non_exhaustive()
    }
}
