use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

use crate::modules::users::domain::Email;

/// A user's active couple as that user sees it (P24): the partner's email,
/// the link date and the shared anniversary. Nothing else about the partner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoupleView {
    pub couple_id: Uuid,
    pub partner_id: Uuid,
    pub partner_email: Email,
    pub linked_at: DateTime<Utc>,
    pub anniversary_on: Option<NaiveDate>,
}
