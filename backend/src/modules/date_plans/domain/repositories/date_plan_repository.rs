//! Storage contract of date plans (P31-P36, P40, P41).
//!
//! Every method that takes a `user_id` only finds plans that user may see
//! (the visibility rule of [`visibility`], written into the SQL): a plan
//! the user may not see behaves exactly like a plan that does not exist
//! (`NotFound` / `None`, P31).
//!
//! Every write runs in one transaction that takes its locks in the order
//! `couples` → `date_plans` → `date_plan_*` rows (P41, extending
//! DECISIONS #27), and checks under the plan's row lock that the plan is
//! still upcoming (and, for together plans, that its couple is still
//! linked); otherwise it fails with `Closed`. The use cases check the same
//! rules first to choose their answer; the repository repeats them under
//! the locks so two concurrent requests cannot both pass.
//!
//! [`visibility`]: crate::modules::date_plans::domain::visibility

use std::fmt;
use std::future::Future;

use chrono::{DateTime, SubsecRound, Utc};
use uuid::Uuid;

use crate::modules::date_plans::domain::{
    Area, Budget, ChatItem, DatePlan, GiftPlan, ItemContent, Mode, Pick, PlanLocation,
    UserLocation, Viewer,
};
use crate::shared::pagination::Page;

/// Boxed storage failure. Only its `Display` chain is ever printed.
pub type StorageError = Box<dyn std::error::Error + Send + Sync>;

#[derive(thiserror::Error)]
pub enum DatePlanRepoError {
    /// No such plan, or the user may not see it (P31: never 403), or (for
    /// picks) the pick is not in that plan.
    #[error("date plan not found")]
    NotFound,
    /// A together plan needs an active couple.
    #[error("user is not linked")]
    NotLinked,
    /// The plan is past or cancelled, or its couple has unlinked: read only.
    #[error("date plan is closed")]
    Closed,
    /// The operation is for the other mode (chat and picks: together;
    /// confirm and partner area: surprise).
    #[error("operation does not fit the plan mode")]
    WrongMode,
    /// The content cannot be written here: a system line from a user, or
    /// anything but a place when confirming.
    #[error("content not allowed here")]
    InvalidContent,
    /// The line is not a place card of this plan.
    #[error("chat item cannot be picked")]
    ItemNotPickable,
    /// The catalogue place does not exist or is hidden (P35).
    #[error("place is unavailable")]
    PlaceUnavailable,
    /// The plan already has a pending pick (P36).
    #[error("a pick is already pending")]
    PickPending,
    /// The pick is not pending (any more) in this plan.
    #[error("pick is not pending")]
    PickNotPending,
    /// The proposer answering their own pick, or the partner withdrawing it.
    #[error("not this user's turn")]
    NotYourTurn,
    /// The plan holds `MAX_ITEMS_PER_PLAN` lines already (P35).
    #[error("chat item limit reached")]
    LimitReached,
    /// Any storage failure. The source is kept for logs, never sent to clients.
    #[error("date plan storage error")]
    Database(#[source] StorageError),
}

/// Written by hand so `{:?}` never prints the `Debug` of a database error,
/// which can hold row values such as a budget or a custom place name.
impl fmt::Debug for DatePlanRepoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::NotFound => "NotFound",
            Self::NotLinked => "NotLinked",
            Self::Closed => "Closed",
            Self::WrongMode => "WrongMode",
            Self::InvalidContent => "InvalidContent",
            Self::ItemNotPickable => "ItemNotPickable",
            Self::PlaceUnavailable => "PlaceUnavailable",
            Self::PickPending => "PickPending",
            Self::PickNotPending => "PickNotPending",
            Self::NotYourTurn => "NotYourTurn",
            Self::LimitReached => "LimitReached",
            Self::Database(error) => return debug_database(f, error.as_ref()),
        };
        f.write_str(name)
    }
}

/// `Database("<display chain>")`, like `shared::error::display_chain`, which
/// the domain cannot import because that module depends on the HTTP layer.
fn debug_database(
    f: &mut fmt::Formatter<'_>,
    error: &(dyn std::error::Error + 'static),
) -> fmt::Result {
    let mut chain = error.to_string();
    let mut source = error.source();
    while let Some(inner) = source {
        chain.push_str(": ");
        chain.push_str(&inner.to_string());
        source = inner.source();
    }
    f.debug_tuple("Database").field(&chain).finish()
}

/// A plan to store. The use case has checked the start time (P31) and that
/// `partner_area` is only given for a surprise plan.
#[derive(Clone, PartialEq)]
pub struct NewDatePlan {
    pub creator_id: Uuid,
    pub mode: Mode,
    pub starts_at: DateTime<Utc>,
    pub outing_budget: Budget,
    pub partner_area: Option<Area>,
    /// The creator's own gift budget (P32).
    pub gift_budget: Option<Budget>,
}

/// Written by hand: only the mode and which optional fields are set.
impl fmt::Debug for NewDatePlan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewDatePlan")
            .field("mode", &self.mode)
            .field("partner_area", &self.partner_area.is_some())
            .field("gift_budget", &self.gift_budget.is_some())
            .finish_non_exhaustive()
    }
}

/// Fields to change; `None` keeps the stored value. `partner_area`:
/// `Some(None)` clears it (surprise only).
#[derive(Clone, Default, PartialEq)]
pub struct PlanChanges {
    pub starts_at: Option<DateTime<Utc>>,
    pub outing_budget: Option<Budget>,
    pub partner_area: Option<Option<Area>>,
}

impl PlanChanges {
    /// Whether applying these changes to `plan` would change a stored
    /// value. Start times are compared at the microsecond precision they are
    /// stored at. The repository decides again under the plan's row lock;
    /// this answer is for choosing what to do before the write (DECISIONS
    /// #41: only a real change counts against the chat limit).
    pub fn would_change(&self, plan: &DatePlan) -> bool {
        let time = self
            .starts_at
            .is_some_and(|at| at.trunc_subsecs(6) != plan.starts_at);
        let budget = self
            .outing_budget
            .is_some_and(|budget| budget.vnd() != plan.outing_budget_vnd);
        let area = self
            .partner_area
            .is_some_and(|area| area.map(|area| area.name()) != plan.partner_area.as_deref());
        time || budget || area
    }
}

/// Written by hand: only which fields are set.
impl fmt::Debug for PlanChanges {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlanChanges")
            .field("starts_at", &self.starts_at.is_some())
            .field("outing_budget", &self.outing_budget.is_some())
            .field("partner_area", &self.partner_area.is_some())
            .finish()
    }
}

/// The confirmed place of a listed plan, without the catalogue place's
/// name: the caller resolves catalogue names in one batch through the
/// places module (no join across modules, no N+1).
#[derive(Clone, PartialEq, Eq)]
pub enum ConfirmedPlace {
    /// A catalogue place, by id.
    Catalogue(Uuid),
    /// The name of a place typed in by hand.
    Custom(String),
}

/// Written by hand so a custom place name is never printed (P43).
impl fmt::Debug for ConfirmedPlace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Catalogue(id) => f.debug_tuple("Catalogue").field(id).finish(),
            Self::Custom(_) => f.write_str("Custom(..)"),
        }
    }
}

/// One row of a plan list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanListEntry {
    pub plan: DatePlan,
    /// `None` until a place is confirmed.
    pub confirmed: Option<ConfirmedPlace>,
}

/// Which people have stored a location for a plan, as flags only (P33:
/// the partner's location is never sent, only `partner_location_set`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocationFlags {
    pub mine: bool,
    pub partner: bool,
}

/// Which list of plans.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListScope {
    /// Active plans whose start time is after `now`, soonest first.
    Upcoming,
    /// Everything else (started or cancelled), latest start first.
    Past,
}

/// The plan after an `update`, and whether any stored value really changed
/// (DECISIONS #41: only a real change counts against the chat limit and
/// wakes the partner's screen).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateOutcome {
    pub plan: DatePlan,
    pub changed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelOutcome {
    Cancelled,
    /// It was cancelled before (by a user or an unlink): nothing changed.
    AlreadyCancelled,
}

/// Storage of date plans, their budgets, locations, chat lines and picks.
pub trait DatePlanRepository: Send + Sync + 'static {
    /// Stores a new active plan and, if given, the creator's gift budget.
    /// Locks the creator's active couple (`FOR SHARE`) first: a together
    /// plan takes its id and fails with `NotLinked` without one; a surprise
    /// plan keeps it when there is one (P41). `WrongMode` for a together
    /// plan with a partner area.
    fn create(
        &self,
        plan: &NewDatePlan,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<DatePlan, DatePlanRepoError>> + Send;

    /// The plan and how the user relates to it, if the user may see it.
    fn get_for_viewer(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
    ) -> impl Future<Output = Result<Option<(DatePlan, Viewer)>, DatePlanRepoError>> + Send;

    /// One page of the plans the user may see in `scope` at `now`, each
    /// with its confirmed place (if any), and the total over all pages.
    /// Ties on the start time are broken by id.
    fn list_for_user(
        &self,
        user_id: Uuid,
        scope: ListScope,
        now: DateTime<Utc>,
        page: Page,
    ) -> impl Future<Output = Result<(Vec<PlanListEntry>, i64), DatePlanRepoError>> + Send;

    /// Applies `changes` to an upcoming plan the user may see. On a together
    /// plan, a real change of the start time or the outing budget adds a
    /// `time_changed` / `budget_changed` system line written by the user
    /// (merged into a line with the same code in the trailing run of system
    /// lines, by either partner, DECISIONS #41). Nothing is written when no value really
    /// changes (`changed: false`). `WrongMode` for a partner area on a
    /// together plan.
    fn update(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        changes: &PlanChanges,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<UpdateOutcome, DatePlanRepoError>> + Send;

    /// Cancels an upcoming plan (`by_user`), cancels its pending pick and
    /// deletes its locations. Already cancelled: `AlreadyCancelled`.
    /// Started (or its couple unlinked): `Closed`.
    fn cancel(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<CancelOutcome, DatePlanRepoError>> + Send;

    /// Sets (`Some`) or deletes (`None`) the user's own gift budget for an
    /// upcoming plan.
    fn set_gift_budget(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        budget: Option<Budget>,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<(), DatePlanRepoError>> + Send;

    /// The user's own gift budget for the plan. Never anyone else's: the
    /// user id is part of the key (P32).
    fn my_gift_budget(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
    ) -> impl Future<Output = Result<Option<Budget>, DatePlanRepoError>> + Send;

    /// Replaces the user's one location for an upcoming plan (P33).
    fn upsert_location(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        location: &PlanLocation,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<(), DatePlanRepoError>> + Send;

    /// Whether `user_id` and anyone else have stored a location for the
    /// plan, in one query that reads no coordinates (for `PlanDetail`'s
    /// `my_location_set` / `partner_location_set`). The caller has checked
    /// visibility.
    fn location_flags(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
    ) -> impl Future<Output = Result<LocationFlags, DatePlanRepoError>> + Send;

    /// Every stored location of the plan with its coordinates. Only for the
    /// suggestion midpoint (Task 6); the caller has checked visibility, and
    /// these values are never sent to clients or logged (P33).
    fn locations(
        &self,
        plan_id: Uuid,
    ) -> impl Future<Output = Result<Vec<UserLocation>, DatePlanRepoError>> + Send;

    /// Every chat line of the plan in `seq` order. Lines written by users
    /// stop at `MAX_ITEMS_PER_PLAN`, but system lines are not capped, so the
    /// total can exceed it; they are bounded instead by the chat limit on
    /// edits and by merging repeats (DECISIONS #41). The caller has checked
    /// visibility.
    fn items(
        &self,
        plan_id: Uuid,
    ) -> impl Future<Output = Result<Vec<ChatItem>, DatePlanRepoError>> + Send;

    /// The plan's pending pick, if any. The caller has checked visibility.
    fn pending_pick(
        &self,
        plan_id: Uuid,
    ) -> impl Future<Output = Result<Option<Pick>, DatePlanRepoError>> + Send;

    /// Adds a user's line to an upcoming together plan with the next `seq`
    /// (computed under the plan's row lock). `WrongMode` on a surprise
    /// plan, `InvalidContent` for a system line, `PlaceUnavailable` for a
    /// hidden or unknown place, `LimitReached` at `MAX_ITEMS_PER_PLAN`.
    fn add_item(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        content: &ItemContent,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<ChatItem, DatePlanRepoError>> + Send;

    /// Proposes place card `item_id` of an upcoming together plan.
    /// `PickPending` when one is pending (also when the unique index
    /// catches a race), `ItemNotPickable` for a line that is not a place
    /// card of this plan, `PlaceUnavailable` for a hidden place.
    fn propose_pick(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        item_id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Pick, DatePlanRepoError>> + Send;

    /// The partner answers pending pick `pick_id`. Accept: the pick is
    /// `accepted`, its card becomes the confirmed place and a `confirmed`
    /// system line is added. Decline: `declined` and a `pick_declined`
    /// line; an earlier confirmation stays. The system line is written by
    /// the user. `PickNotPending` when the pick is not pending in this
    /// plan, `NotYourTurn` for the proposer, `PlaceUnavailable` when
    /// accepting a card whose place was hidden since.
    fn respond_pick(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        pick_id: Uuid,
        accept: bool,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Pick, DatePlanRepoError>> + Send;

    /// The proposer withdraws pending pick `pick_id` and a
    /// `pick_withdrawn` line is added. `Ok(None)` when it is not pending in
    /// this plan (idempotent); `NotYourTurn` for the partner.
    fn withdraw_pick(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        pick_id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Option<Pick>, DatePlanRepoError>> + Send;

    /// The creator of an upcoming surprise plan chooses a place: adds a
    /// place line and makes it the confirmed place (P36). `WrongMode` on a
    /// together plan, `InvalidContent` for anything but a place,
    /// `PlaceUnavailable`, `LimitReached`.
    fn confirm_surprise(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        place: &ItemContent,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<DatePlan, DatePlanRepoError>> + Send;

    /// Deletes the locations of every plan that is cancelled or has started
    /// by `now` (P48), and returns how many were deleted.
    fn delete_stale_locations(
        &self,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<u64, DatePlanRepoError>> + Send;

    /// For gift suggestions (plan 4): every active plan the user may see
    /// whose start time is after `now`, soonest first (ties by id), each
    /// with the user's own gift budget only. One query.
    fn gift_plans_for_user(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Vec<GiftPlan>, DatePlanRepoError>> + Send;

    /// For gift suggestions (plan 4): the plan with the user's own gift
    /// budget, if the user may see it, whatever its status or time. One
    /// query.
    fn gift_plan_for_user(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
    ) -> impl Future<Output = Result<Option<GiftPlan>, DatePlanRepoError>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, thiserror::Error)]
    #[error("check constraint violated")]
    struct Outer(#[source] Inner);

    /// Stands in for a database error whose `Debug` holds row values.
    #[derive(thiserror::Error)]
    #[error("inner")]
    struct Inner;

    impl fmt::Debug for Inner {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("Failing row contains (4444444)")
        }
    }

    #[test]
    fn debug_prints_only_the_display_chain() {
        let debug = format!("{:?}", DatePlanRepoError::Database(Box::new(Outer(Inner))));
        assert_eq!(debug, r#"Database("check constraint violated: inner")"#);
        assert_eq!(
            format!("{:?}", DatePlanRepoError::PickPending),
            "PickPending"
        );
    }

    #[test]
    fn confirmed_place_debug_hides_custom_names() {
        let debug = format!("{:?}", ConfirmedPlace::Custom("Nhà Bí Mật".to_owned()));
        assert_eq!(debug, "Custom(..)");
    }

    #[test]
    fn would_change_compares_every_given_field_with_the_plan() {
        use crate::modules::date_plans::domain::{Areas, PlanStatus};

        let start: DateTime<Utc> = "2026-12-14T12:00:00.123456Z".parse().expect("time");
        let plan = DatePlan {
            id: Uuid::nil(),
            creator_id: Uuid::nil(),
            couple_id: None,
            mode: Mode::Surprise,
            starts_at: start,
            outing_budget_vnd: 500_000,
            partner_area: Some("Quận 3".to_owned()),
            status: PlanStatus::Active,
            cancel_reason: None,
            confirmed_item_id: None,
        };
        let same = [
            PlanChanges::default(),
            PlanChanges {
                // Nanoseconds are not stored.
                starts_at: Some(start + chrono::Duration::nanoseconds(400)),
                outing_budget: Budget::outing(500_000).ok(),
                partner_area: Some(Areas::find("Quận 3")),
            },
        ];
        for changes in same {
            assert!(!changes.would_change(&plan), "{changes:?}");
        }
        let different = [
            PlanChanges {
                starts_at: Some(start + chrono::Duration::microseconds(1)),
                ..PlanChanges::default()
            },
            PlanChanges {
                outing_budget: Budget::outing(500_001).ok(),
                ..PlanChanges::default()
            },
            PlanChanges {
                partner_area: Some(None),
                ..PlanChanges::default()
            },
            PlanChanges {
                partner_area: Some(Areas::find("Quận 1")),
                ..PlanChanges::default()
            },
        ];
        for changes in different {
            assert!(changes.would_change(&plan), "{changes:?}");
        }
    }

    #[test]
    fn inputs_debug_hides_values() {
        let plan = NewDatePlan {
            creator_id: Uuid::nil(),
            mode: Mode::Surprise,
            starts_at: "2026-12-14T12:00:00Z".parse().expect("time"),
            outing_budget: Budget::outing(777_777).expect("valid"),
            partner_area: None,
            gift_budget: Budget::gift(4_444_444).ok(),
        };
        let debug = format!("{plan:?}");
        assert!(
            !debug.contains("777777") && !debug.contains("2026"),
            "{debug}"
        );
        let changes = PlanChanges {
            starts_at: Some(plan.starts_at),
            ..PlanChanges::default()
        };
        assert!(!format!("{changes:?}").contains("2026"));
    }
}
