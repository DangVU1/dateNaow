use uuid::Uuid;

use crate::shared::actor::Actor;

#[derive(Debug, Clone, Copy)]
pub struct GetPlanQuery {
    pub actor: Actor,
    pub plan_id: Uuid,
}
