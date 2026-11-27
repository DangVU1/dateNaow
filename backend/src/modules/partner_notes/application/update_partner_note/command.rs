use std::fmt;

use uuid::Uuid;

use crate::shared::actor::Actor;

pub struct UpdatePartnerNoteCommand {
    pub actor: Actor,
    pub id: Uuid,
    pub body: String,
}

/// Written by hand so the note text is never printed.
impl fmt::Debug for UpdatePartnerNoteCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UpdatePartnerNoteCommand")
            .field("actor", &self.actor)
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}
