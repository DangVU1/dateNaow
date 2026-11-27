use chrono::{DateTime, Utc};

use crate::modules::couples::domain::InviteCode;

/// A user's one open invite: not used, not revoked and not expired (P14).
/// `Debug` hides the code (see `InviteCode`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenInvite {
    pub code: InviteCode,
    pub expires_at: DateTime<Utc>,
}
