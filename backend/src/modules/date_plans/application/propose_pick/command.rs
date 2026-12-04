use uuid::Uuid;

use crate::shared::actor::Actor;

#[derive(Debug, Clone)]
pub struct ProposePickCommand {
    pub actor: Actor,
    pub plan_id: Uuid,
    /// The place card to propose.
    pub item_id: Uuid,
}
