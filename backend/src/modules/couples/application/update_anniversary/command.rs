use chrono::NaiveDate;

use crate::shared::actor::Actor;

#[derive(Debug, Clone, Copy)]
pub struct UpdateAnniversaryCommand {
    pub actor: Actor,
    /// `None` clears it.
    pub anniversary_on: Option<NaiveDate>,
}
