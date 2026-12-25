//! A gift idea of the catalogue (spec §6.8, P56), kept by admins. Admin
//! data, not private: `Debug` prints everything.

use uuid::Uuid;

use crate::modules::gifts::domain::GiftIdeaFields;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftIdea {
    pub id: Uuid,
    pub fields: GiftIdeaFields,
    /// Hidden ideas are never suggested and never count for the average
    /// price or the occasion fit of a wish (P54).
    pub hidden: bool,
}
