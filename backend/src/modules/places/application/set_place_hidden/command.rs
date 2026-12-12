use uuid::Uuid;

use crate::shared::actor::Actor;

#[derive(Debug, Clone)]
pub struct SetPlaceHiddenCommand {
    pub actor: Actor,
    pub id: Uuid,
    /// `true` hides the place, `false` shows it again.
    pub hidden: bool,
}
