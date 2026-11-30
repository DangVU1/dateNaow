use uuid::Uuid;

use crate::shared::actor::Actor;

#[derive(Debug, Clone, Copy)]
pub struct DismissUnrecognizedCommand {
    pub actor: Actor,
    pub id: Uuid,
}
