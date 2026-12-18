//! Storage contract of occasion states and the "already chosen" history
//! (P58, P59, P62; plan 4 Task 5). Every operation is keyed by the user id
//! the caller took from the token; nothing here reads another user's rows,
//! except `chosen_before`, which the caller keys on the giver.
//!
//! Every write is one transaction that first makes sure the row of
//! `(user_id, occasion_key)` exists (`INSERT … ON CONFLICT DO NOTHING`) and
//! then locks it (`SELECT … FOR UPDATE`), so two requests of one user for
//! one occasion run one after the other (Review Focus 5). Lock order:
//! `users` → `couples`/`couple_members` → `date_plans` → `date_plan_*` →
//! `gift_*` (P62): the insert only takes key-share locks on the `users` and
//! `date_plans` rows it references, and nothing here locks those tables
//! after a `gift_*` row.

use std::collections::BTreeSet;
use std::fmt;
use std::future::Future;

use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

use crate::modules::gifts::domain::{
    GiftAnswer, GiftKey, OccasionKey, OccasionState, ReminderStage,
};
use crate::shared::error::display_chain;

/// Boxed storage failure. Only its `Display` chain is ever printed.
pub type StorageError = Box<dyn std::error::Error + Send + Sync>;

#[derive(thiserror::Error)]
pub enum GiftOccasionRepoError {
    /// "Chosen" with no gift being shown for the occasion: nothing was
    /// written.
    #[error("no gift is being shown for this occasion")]
    NoCurrent,
    /// Any storage failure, a stored row the domain rejects, or a request
    /// the table forbids (a budget on a plan occasion, a window past the
    /// third). The source is kept for logs, never sent to clients; it never
    /// holds row values.
    #[error("gift occasion storage error")]
    Database(#[source] StorageError),
}

/// Written by hand: prints only the `Display` chain of a storage error,
/// never row values.
impl fmt::Debug for GiftOccasionRepoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCurrent => f.write_str("NoCurrent"),
            Self::Database(error) => f
                .debug_tuple("Database")
                .field(&display_chain(error.as_ref()))
                .finish(),
        }
    }
}

pub trait GiftOccasionRepository: Send + Sync + 'static {
    /// The stored states of `keys` for the user, in one query without a
    /// lock. Keys with no row are left out: the caller uses
    /// [`OccasionState::new`] for them.
    fn state(
        &self,
        user_id: Uuid,
        keys: &[OccasionKey],
    ) -> impl Future<Output = Result<Vec<OccasionState>, GiftOccasionRepoError>> + Send;

    /// Marks the reminder of `stage` as shown at `now` (P50). `false` when
    /// it was already shown: the caller shows nothing.
    fn mark_reminder(
        &self,
        user_id: Uuid,
        key: &OccasionKey,
        stage: ReminderStage,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<bool, GiftOccasionRepoError>> + Send;

    /// Records a random suggestion of window `window_index` (0..=2) on the
    /// Vietnam day `today` (P51). `false`, with nothing changed, when that
    /// window is already past, the cat appeared today, or the user answered.
    fn record_appearance(
        &self,
        user_id: Uuid,
        key: &OccasionKey,
        window_index: u8,
        today: NaiveDate,
    ) -> impl Future<Output = Result<bool, GiftOccasionRepoError>> + Send;

    /// Sets or clears the gift budget of a calendar or casual occasion. A
    /// plan key fails without a query: a plan's budget lives in
    /// `date_plan_gift_budgets` (P32, P58).
    fn set_budget(
        &self,
        user_id: Uuid,
        key: &OccasionKey,
        amount_vnd: Option<i64>,
    ) -> impl Future<Output = Result<(), GiftOccasionRepoError>> + Send;

    /// Shows `gift_key`: it becomes the current gift and joins the shown
    /// keys unless already there (compared as [`GiftKey`], so case does not
    /// matter). `restart` empties the shown keys first. At most
    /// [`MAX_SHOWN`](crate::modules::gifts::domain::MAX_SHOWN) keys are kept:
    /// one more is a storage error (`selection::next` stops there).
    fn show(
        &self,
        user_id: Uuid,
        key: &OccasionKey,
        gift_key: &GiftKey,
        restart: bool,
    ) -> impl Future<Output = Result<(), GiftOccasionRepoError>> + Send;

    /// "Không" to a reminder: no more reminders for the occasion. Keeps the
    /// first time.
    fn dismiss(
        &self,
        user_id: Uuid,
        key: &OccasionKey,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<(), GiftOccasionRepoError>> + Send;

    /// Stores the answer. `Chosen` needs a current gift (`NoCurrent`
    /// otherwise, nothing written) and adds it to the history of the giver
    /// and `couple_id` (`None`: unlinked) in the same transaction. Any new
    /// answer first removes the gift this giver chose earlier for the same
    /// occasion in the same couple (P52: a new answer replaces the old one).
    fn answer(
        &self,
        user_id: Uuid,
        key: &OccasionKey,
        answer: GiftAnswer,
        couple_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<(), GiftOccasionRepoError>> + Send;

    /// The gifts the giver chose for this couple (`None`: while unlinked)
    /// on any occasion but `except_key`. A stored key that cannot be read
    /// is skipped and logged by row id only.
    fn chosen_before(
        &self,
        giver_id: Uuid,
        couple_id: Option<Uuid>,
        except_key: &OccasionKey,
    ) -> impl Future<Output = Result<BTreeSet<GiftKey>, GiftOccasionRepoError>> + Send;
}
