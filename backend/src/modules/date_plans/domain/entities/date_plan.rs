//! A date plan, its lifecycle and who may see it (P31).

use std::fmt;

use chrono::{DateTime, Months, Utc};
use uuid::Uuid;

use crate::modules::date_plans::domain::enums::mode::Mode;

code_enum! {
    /// Stored status. "Past" is not stored: it follows from the start time.
    pub enum PlanStatus / ParsePlanStatusError ("plan status") {
        Active => "active",
        /// Kept as history with the label "Đã hủy" (P31).
        Cancelled => "cancelled",
    }
}

code_enum! {
    /// Why a plan was cancelled.
    pub enum CancelReason / ParseCancelReasonError ("cancel reason") {
        /// A person who sees the plan cancelled it.
        ByUser => "by_user",
        /// The couple unlinked before the plan started (P41).
        Unlinked => "unlinked",
    }
}

/// Where a plan is in its life at a given time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Not cancelled and its start time is still ahead: the only phase
    /// that accepts writes.
    Upcoming,
    /// Not cancelled and its start time has come: read-only history.
    Past,
    /// Cancelled, whatever the time: read-only history.
    Cancelled,
}

/// How the person asking relates to a plan they may see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viewer {
    /// The person who created the plan.
    Creator,
    /// The other member of the plan's couple (together plans only).
    CouplePartner,
}

/// A stored date plan.
///
/// `Debug` is written by hand: it prints only the id, mode and status,
/// never the time, budget, area or the people (P43).
#[derive(Clone, PartialEq, Eq)]
pub struct DatePlan {
    pub id: Uuid,
    pub creator_id: Uuid,
    /// Together: always set. Surprise: the creator's couple when the plan
    /// was created while linked (so unlinking cancels it, P41), else `None`.
    pub couple_id: Option<Uuid>,
    pub mode: Mode,
    pub starts_at: DateTime<Utc>,
    pub outing_budget_vnd: i64,
    /// Surprise only: the partner's area (plan 3 Appendix A), chosen by
    /// the creator.
    pub partner_area: Option<String>,
    pub status: PlanStatus,
    pub cancel_reason: Option<CancelReason>,
    /// The chat line of the chosen place, if one was confirmed.
    pub confirmed_item_id: Option<Uuid>,
}

impl DatePlan {
    /// `Cancelled` wins over the time; otherwise the plan is `Past` from
    /// its start time on (P31: "tới giờ thì thành lịch sử").
    pub fn phase(&self, now: DateTime<Utc>) -> Phase {
        phase_at(self.status, self.starts_at, now)
    }
}

/// The phase of a plan with this stored `status` and start time at `now`:
/// `Cancelled` wins over the time; otherwise `Past` from the start time on.
pub fn phase_at(status: PlanStatus, starts_at: DateTime<Utc>, now: DateTime<Utc>) -> Phase {
    if status == PlanStatus::Cancelled {
        Phase::Cancelled
    } else if now >= starts_at {
        Phase::Past
    } else {
        Phase::Upcoming
    }
}

impl fmt::Debug for DatePlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DatePlan")
            .field("id", &self.id)
            .field("mode", &self.mode)
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

/// How far ahead a plan may start (P31): at most this many months after
/// the moment it is created or moved.
pub const MAX_MONTHS_AHEAD: u32 = 12;

/// Whether a plan may be created with, or moved to, `starts_at` at `now`
/// (P31): strictly after `now` and at most one year ahead.
pub fn start_is_allowed(starts_at: DateTime<Utc>, now: DateTime<Utc>) -> bool {
    starts_at > now
        && now
            .checked_add_months(Months::new(MAX_MONTHS_AHEAD))
            .is_some_and(|latest| starts_at <= latest)
}

/// Who may see `plan` (P31). Surprise: only its creator. Together: anyone
/// who has ever been a member of the plan's couple, still linked or not
/// (`member_of_plan_couple`, history stays with both). Every use case calls
/// this first; `None` means 404, the same answer as a plan that does not
/// exist.
pub fn visibility(plan: &DatePlan, user_id: Uuid, member_of_plan_couple: bool) -> Option<Viewer> {
    viewer_of(
        plan.mode,
        plan.creator_id,
        plan.couple_id,
        user_id,
        member_of_plan_couple,
    )
}

/// The rule of [`visibility`] on a plan's mode, creator and couple alone,
/// for reads that do not load a whole `DatePlan` (gift plans, plan 4).
pub fn viewer_of(
    mode: Mode,
    creator_id: Uuid,
    couple_id: Option<Uuid>,
    user_id: Uuid,
    member_of_plan_couple: bool,
) -> Option<Viewer> {
    let creator = creator_id == user_id;
    match mode {
        Mode::Surprise => creator.then_some(Viewer::Creator),
        Mode::Together if !member_of_plan_couple || couple_id.is_none() => None,
        Mode::Together if creator => Some(Viewer::Creator),
        Mode::Together => Some(Viewer::CouplePartner),
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;

    fn start() -> DateTime<Utc> {
        "2026-12-14T12:00:00Z".parse().expect("valid timestamp")
    }

    fn plan(mode: Mode) -> DatePlan {
        DatePlan {
            id: Uuid::new_v4(),
            creator_id: Uuid::new_v4(),
            couple_id: Some(Uuid::new_v4()),
            mode,
            starts_at: start(),
            outing_budget_vnd: 500_000,
            partner_area: None,
            status: PlanStatus::Active,
            cancel_reason: None,
            confirmed_item_id: None,
        }
    }

    #[test]
    fn surprise_is_visible_only_to_creator() {
        let plan = plan(Mode::Surprise);
        assert_eq!(
            visibility(&plan, plan.creator_id, false),
            Some(Viewer::Creator)
        );
        assert_eq!(
            visibility(&plan, plan.creator_id, true),
            Some(Viewer::Creator)
        );
        // The partner is a member of the couple, and still cannot see it.
        let partner = Uuid::new_v4();
        assert_eq!(visibility(&plan, partner, true), None);
        assert_eq!(visibility(&plan, partner, false), None);
    }

    #[test]
    fn together_is_visible_to_current_and_former_members() {
        let plan = plan(Mode::Together);
        // "Member" includes members who have left the couple since.
        assert_eq!(
            visibility(&plan, plan.creator_id, true),
            Some(Viewer::Creator)
        );
        let partner = Uuid::new_v4();
        assert_eq!(
            visibility(&plan, partner, true),
            Some(Viewer::CouplePartner)
        );
        assert_eq!(visibility(&plan, Uuid::new_v4(), false), None);
        // Membership is what counts, not having created it.
        assert_eq!(visibility(&plan, plan.creator_id, false), None);
        // A together plan always has a couple; without one nobody sees it.
        let broken = DatePlan {
            couple_id: None,
            ..plan.clone()
        };
        assert_eq!(visibility(&broken, broken.creator_id, true), None);
    }

    #[test]
    fn phase_is_past_from_start_time_and_cancelled_wins() {
        let mut plan = plan(Mode::Together);
        assert_eq!(
            plan.phase(start() - Duration::microseconds(1)),
            Phase::Upcoming
        );
        assert_eq!(plan.phase(start()), Phase::Past);
        assert_eq!(plan.phase(start() + Duration::days(1)), Phase::Past);

        plan.status = PlanStatus::Cancelled;
        plan.cancel_reason = Some(CancelReason::ByUser);
        assert_eq!(plan.phase(start() - Duration::days(1)), Phase::Cancelled);
        assert_eq!(plan.phase(start() + Duration::days(1)), Phase::Cancelled);
    }

    #[test]
    fn start_must_be_ahead_and_within_a_year() {
        let now = start();
        assert!(!start_is_allowed(now, now), "now is not in the future");
        assert!(!start_is_allowed(now - Duration::minutes(1), now));
        assert!(start_is_allowed(now + Duration::microseconds(1), now));
        let latest: DateTime<Utc> = "2027-12-14T12:00:00Z".parse().expect("valid");
        assert!(start_is_allowed(latest, now), "exactly one year ahead");
        assert!(!start_is_allowed(latest + Duration::microseconds(1), now));
    }

    #[test]
    fn status_and_reason_codes_round_trip() {
        for status in PlanStatus::ALL {
            assert_eq!(status.as_str().parse::<PlanStatus>(), Ok(*status));
        }
        for reason in CancelReason::ALL {
            assert_eq!(reason.as_str().parse::<CancelReason>(), Ok(*reason));
        }
        assert_eq!(CancelReason::ByUser.as_str(), "by_user");
    }

    #[test]
    fn debug_hides_time_budget_and_area() {
        let mut plan = plan(Mode::Surprise);
        plan.outing_budget_vnd = 4_444_444;
        plan.partner_area = Some("Quận 3".to_owned());
        let debug = format!("{plan:?}");
        assert!(!debug.contains("4444444"), "{debug}");
        assert!(!debug.contains("Quận"), "{debug}");
        assert!(!debug.contains("2026"), "{debug}");
        assert!(!debug.contains(&plan.creator_id.to_string()), "{debug}");
    }
}
