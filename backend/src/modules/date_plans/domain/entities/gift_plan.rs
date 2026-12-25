//! A date plan as gift suggestions see it (plan 4): the plan's own facts and
//! the reader's own gift budget, never the partner's (P32).

use std::fmt;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::modules::date_plans::domain::entities::date_plan::{Phase, PlanStatus, phase_at};
use crate::modules::date_plans::domain::enums::mode::Mode;

/// One plan the reader may see (P31), read for gift suggestions.
///
/// `Debug` is written by hand: it prints only the id, mode and status, never
/// the time or the budget (P43; budgets are never logged).
#[derive(Clone, PartialEq, Eq)]
pub struct GiftPlan {
    pub plan_id: Uuid,
    pub mode: Mode,
    /// Together: always set. Surprise: the creator's couple when the plan
    /// was created while linked, else `None` (as `DatePlan::couple_id`).
    pub couple_id: Option<Uuid>,
    pub starts_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    /// The stored status, for `phase`.
    pub status: PlanStatus,
    /// The reader's own gift budget for this plan; the user id is part of
    /// the key, so it is never anyone else's.
    pub my_gift_budget_vnd: Option<i64>,
}

impl GiftPlan {
    /// Same rule as `DatePlan::phase`.
    pub fn phase(&self, now: DateTime<Utc>) -> Phase {
        phase_at(self.status, self.starts_at, now)
    }
}

impl fmt::Debug for GiftPlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GiftPlan")
            .field("plan_id", &self.plan_id)
            .field("mode", &self.mode)
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;

    fn plan(status: PlanStatus) -> GiftPlan {
        GiftPlan {
            plan_id: Uuid::from_u128(0x1),
            mode: Mode::Surprise,
            couple_id: None,
            starts_at: "2026-12-14T12:00:00Z".parse().expect("valid timestamp"),
            created_at: "2026-12-01T12:00:00Z".parse().expect("valid timestamp"),
            status,
            my_gift_budget_vnd: Some(4_444_444),
        }
    }

    #[test]
    fn phase_follows_the_date_plan_rule() {
        let active = plan(PlanStatus::Active);
        let start = active.starts_at;
        assert_eq!(
            active.phase(start - Duration::microseconds(1)),
            Phase::Upcoming
        );
        assert_eq!(active.phase(start), Phase::Past);
        let cancelled = plan(PlanStatus::Cancelled);
        assert_eq!(cancelled.phase(start - Duration::days(1)), Phase::Cancelled);
    }

    #[test]
    fn debug_hides_time_and_budget() {
        let debug = format!("{:?}", plan(PlanStatus::Active));
        assert!(!debug.contains("4444444"), "{debug}");
        assert!(!debug.contains("2026"), "{debug}");
    }
}
