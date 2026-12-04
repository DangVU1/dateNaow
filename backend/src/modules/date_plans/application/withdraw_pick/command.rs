use uuid::Uuid;

use crate::shared::actor::Actor;

#[derive(Debug, Clone)]
pub struct WithdrawPickCommand {
    pub actor: Actor,
    pub plan_id: Uuid,
    pub pick_id: Uuid,
}
