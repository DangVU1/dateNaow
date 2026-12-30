//! Storage contract of occasion states and the "already chosen" history
//! (P58, P59, P62; plan 4 Task 5). Every operation is keyed by the user id
//! the caller took from the token; nothing here reads another user's rows,
//! except `chosen_before`, which the caller keys on the giver.
//!
//! Every write is one transaction. It first locks the user's `users` row
//! and the user's current couple (`FOR SHARE`) and checks that this couple
//! is still the one the caller built its request from (`couple_id`, `None`
//! while single): otherwise it writes nothing and returns
//! [`GiftOccasionRepoError::CoupleChanged`], because linking (DECISIONS #60)
//! and unlinking (P62) delete the user's occasion states, and a late write
//! would bring back a state of the other era. Then it makes sure the row of
//! `(user_id, occasion_key)` exists (`INSERT … ON CONFLICT DO NOTHING`) and
//! locks it (`SELECT … FOR UPDATE`), so two requests of one user for one
//! occasion run one after the other (Review Focus 5). Lock order: `users` →
//! `couples`/`couple_members` → `date_plans` → `date_plan_*` → `gift_*`
//! (P62): the insert only takes key-share locks on the `users` and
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
    /// The user's current couple (or being single) is not the one the
    /// write was built for: an unlink or a link happened in between.
    /// Nothing was written; the caller builds its request again.
    #[error("the user's couple changed")]
    CoupleChanged,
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
            Self::CoupleChanged => f.write_str("CoupleChanged"),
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
    ///
    /// `couple_id` of every write: the couple the caller built its request
    /// from (`None`: single). Any other current couple gives
    /// `CoupleChanged`, with nothing written.
    fn mark_reminder(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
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
        couple_id: Option<Uuid>,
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
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        amount_vnd: Option<i64>,
    ) -> impl Future<Output = Result<(), GiftOccasionRepoError>> + Send;

    /// Shows `gift_key`: it becomes the current gift and joins the shown
    /// keys unless already there (compared as [`GiftKey`], so case does not
    /// matter). `restart` empties the shown keys first. At most
    /// [`MAX_SHOWN`](crate::modules::gifts::domain::MAX_SHOWN) keys are kept:
    /// one more changes nothing and answers `false`. `selection::next` stops
    /// there too, but another tab may have filled the round since it read.
    fn show(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        gift_key: &GiftKey,
        restart: bool,
    ) -> impl Future<Output = Result<bool, GiftOccasionRepoError>> + Send;

    /// Ends the round of suggestions: no gift is being shown and none
    /// counts as shown. For a new round ("Gợi ý quà") in which nothing fits,
    /// so "Chốt món này" cannot choose a gift of the round before.
    fn clear_round(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
    ) -> impl Future<Output = Result<(), GiftOccasionRepoError>> + Send;

    /// "Không" to a reminder: no more reminders for the occasion. Keeps the
    /// first time.
    fn dismiss(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<(), GiftOccasionRepoError>> + Send;

    /// Stores the answer. `Chosen` needs a current gift (`NoCurrent`
    /// otherwise, nothing written) and adds it to the history of the giver
    /// and `couple_id` (`None`: unlinked) in the same transaction. Any new
    /// answer but `Ready` first removes the gift this giver chose earlier
    /// for the same occasion in the same couple (P52: a new answer replaces
    /// the old one): under `key` or any of `same_evening`, the other keys of
    /// the same occasion (a plan and the calendar occasion on its day, P49).
    /// A new row is stored under `key`. `Ready` ("Sẵn sàng rồi" to a
    /// reminder) is stored only when there is no answer yet: it never
    /// replaces a chosen gift, nor touches the history.
    fn answer(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        same_evening: &[OccasionKey],
        answer: GiftAnswer,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<(), GiftOccasionRepoError>> + Send;

    /// The gifts the giver chose for this couple (`None`: while unlinked)
    /// on any occasion but those of `except` (the keys of the current
    /// occasion: a plan and the calendar occasion on its day count as one,
    /// P49). A stored key that cannot be read is skipped and logged by row
    /// id only.
    fn chosen_before(
        &self,
        giver_id: Uuid,
        couple_id: Option<Uuid>,
        except: &[OccasionKey],
    ) -> impl Future<Output = Result<BTreeSet<GiftKey>, GiftOccasionRepoError>> + Send;
}
