use crate::modules::partner_notes::domain::{PartnerBirthday, PartnerNote};
use crate::shared::actor::Actor;

#[derive(Debug, Clone, Copy)]
pub struct ListPartnerNotesQuery {
    pub actor: Actor,
}

/// Everything the "Về người ấy" page shows. Notes are oldest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartnerNotesOverview {
    pub birthday: Option<PartnerBirthday>,
    pub notes: Vec<PartnerNote>,
}
