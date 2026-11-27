use std::fmt;

use crate::shared::actor::Actor;

/// The author is the actor, taken from the access token.
pub struct CreatePartnerNoteCommand {
    pub actor: Actor,
    pub body: String,
}

/// Written by hand so the note text is never printed.
impl fmt::Debug for CreatePartnerNoteCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CreatePartnerNoteCommand")
            .field("actor", &self.actor)
            .finish_non_exhaustive()
    }
}
