//! A proposal to choose one place card (P36). At most one pick per plan is
//! pending at a time; the database enforces it (`uq_date_plan_picks_pending`).

use chrono::{DateTime, Utc};
use uuid::Uuid;

code_enum! {
    /// Where a pick stands.
    pub enum PickStatus / ParsePickStatusError ("pick status") {
        /// Waiting for the partner (♥ or ✕).
        Pending => "pending",
        /// The partner chose ♥: the card became the plan's place.
        Accepted => "accepted",
        /// The partner chose ✕.
        Declined => "declined",
        /// The proposer took it back.
        Withdrawn => "withdrawn",
        /// The plan was cancelled while it was pending.
        Cancelled => "cancelled",
    }
}

/// A stored pick. `resolved_at` is set exactly when it is no longer pending.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub id: Uuid,
    pub plan_id: Uuid,
    pub item_id: Uuid,
    pub proposer_id: Uuid,
    pub status: PickStatus,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pick_status_codes_round_trip() {
        for status in PickStatus::ALL {
            assert_eq!(status.as_str().parse::<PickStatus>(), Ok(*status));
        }
        assert_eq!("done".parse::<PickStatus>(), Err(ParsePickStatusError));
    }
}
