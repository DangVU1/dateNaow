use uuid::Uuid;

use crate::modules::places::application::create_place::PlaceDraft;
use crate::shared::actor::Actor;

#[derive(Debug, Clone)]
pub struct UpdatePlaceCommand {
    pub actor: Actor,
    pub id: Uuid,
    /// Replaces every field, as for create.
    pub input: PlaceDraft,
}
