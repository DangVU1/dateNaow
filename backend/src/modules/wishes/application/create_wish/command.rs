use std::fmt;

use crate::shared::actor::Actor;

/// The owner is the actor, taken from the access token.
pub struct CreateWishCommand {
    pub actor: Actor,
    pub body: String,
}

/// Written by hand so the wish text is never printed.
impl fmt::Debug for CreateWishCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CreateWishCommand")
            .field("actor", &self.actor)
            .finish_non_exhaustive()
    }
}
