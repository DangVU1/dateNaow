use std::fmt;

use uuid::Uuid;

use crate::shared::actor::Actor;

/// Raw values from the request: exactly one of `{lat, lng}` and `{area}`,
/// checked by the handler.
#[derive(Clone)]
pub struct SetLocationCommand {
    pub actor: Actor,
    pub plan_id: Uuid,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub area: Option<String>,
}

/// Written by hand: coordinates and areas never reach a log (P33, P43).
impl fmt::Debug for SetLocationCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SetLocationCommand")
            .field("actor", &self.actor)
            .field("plan_id", &self.plan_id)
            .finish_non_exhaustive()
    }
}
