use uuid::Uuid;

use crate::shared::actor::Actor;

#[derive(Debug, Clone)]
pub struct SetGiftIdeaHiddenCommand {
    pub actor: Actor,
    pub id: Uuid,
    /// `true` hides the idea, `false` shows it again.
    pub hidden: bool,
}
