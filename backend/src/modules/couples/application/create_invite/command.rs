use crate::shared::actor::Actor;

#[derive(Debug, Clone, Copy)]
pub struct CreateInviteCommand {
    pub actor: Actor,
}
