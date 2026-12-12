use std::fmt;

use crate::shared::actor::Actor;

pub struct SetPartnerNicknameCommand {
    pub actor: Actor,
    /// As typed. `None`, or nothing visible after cleaning, clears it.
    pub nickname: Option<String>,
}

/// Written by hand so the nickname, which the user wrote, is never printed.
impl fmt::Debug for SetPartnerNicknameCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SetPartnerNicknameCommand")
            .field("actor", &self.actor)
            .finish_non_exhaustive()
    }
}
