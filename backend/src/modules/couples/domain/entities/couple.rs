use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

use crate::modules::couples::domain::PartnerNickname;
use crate::modules::users::domain::Email;

/// A user's active couple as that user sees it (P24): the partner's email,
/// the link date and the shared anniversary. Nothing else about the partner.
/// `partner_nickname` is the viewer's **own** private nickname for the
/// partner (DECISIONS #34), never the one the partner chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoupleView {
    pub couple_id: Uuid,
    pub partner_id: Uuid,
    pub partner_email: Email,
    pub linked_at: DateTime<Utc>,
    pub anniversary_on: Option<NaiveDate>,
    /// Its `Debug` prints only the length.
    pub partner_nickname: Option<PartnerNickname>,
}
