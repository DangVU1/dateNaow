use crate::shared::actor::Actor;

#[derive(Debug, Clone, Copy)]
pub struct UnlinkCommand {
    pub actor: Actor,
}
