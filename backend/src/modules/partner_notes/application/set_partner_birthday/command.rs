use std::fmt;

use crate::shared::actor::Actor;

/// The date is checked by the handler against today in Vietnam time.
#[derive(Clone, Copy)]
pub struct SetPartnerBirthdayCommand {
    pub actor: Actor,
    pub day: i16,
    pub month: i16,
    pub year: Option<i16>,
}

/// Written by hand so the date is never printed.
impl fmt::Debug for SetPartnerBirthdayCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SetPartnerBirthdayCommand")
            .field("actor", &self.actor)
            .finish_non_exhaustive()
    }
}
