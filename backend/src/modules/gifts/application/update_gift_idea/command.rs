use uuid::Uuid;

use crate::modules::gifts::application::create_gift_idea::GiftIdeaDraft;
use crate::shared::actor::Actor;

#[derive(Debug, Clone)]
pub struct UpdateGiftIdeaCommand {
    pub actor: Actor,
    pub id: Uuid,
    /// Replaces every field, as for create.
    pub input: GiftIdeaDraft,
}
