use std::fmt;

use uuid::Uuid;

use crate::shared::actor::Actor;

pub struct UpdateWishCommand {
    pub actor: Actor,
    pub id: Uuid,
    pub body: String,
}

/// Written by hand so the wish text is never printed.
impl fmt::Debug for UpdateWishCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UpdateWishCommand")
            .field("actor", &self.actor)
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}
