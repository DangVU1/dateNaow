use std::fmt;

use crate::modules::gifts::application::suggest_gift::GiftSuggestion;
use crate::modules::gifts::domain::{OccasionKey, ReminderStage};
use crate::shared::actor::Actor;

/// Body of `POST /cat/next`, as sent: the use case checks it.
#[derive(Clone)]
pub struct NextCatBubbleCommand {
    pub actor: Actor,
    /// `home` or `date_plan`.
    pub context: String,
    /// The plan of a `date_plan` page (a UUID); never with `home`.
    pub plan_id: Option<String>,
}

/// Written by hand: the plan id stays out of logs (P63).
impl fmt::Debug for NextCatBubbleCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NextCatBubbleCommand")
            .field("actor", &self.actor)
            .field("has_plan_id", &self.plan_id.is_some())
            .finish_non_exhaustive()
    }
}

/// One bubble of the cat. Never holds a wish's text or id, nor anybody
/// else's budget: only the occasion, flags and the gift picked for the
/// caller.
#[derive(Clone, PartialEq, Eq)]
pub enum CatBubble {
    /// A reminder of a holiday, birthday or anniversary (P50), always for
    /// the calendar occasion's own key, even when a plan falls on its day.
    Reminder {
        stage: ReminderStage,
        /// A plan the caller sees on that day, or the caller's budget for
        /// the occasion. Always `false` for an early reminder.
        prepared: bool,
        /// A visible upcoming plan is on that day: P50's late line "bạn đã
        /// sẵn sàng cho buổi date chưa?". `prepared` without `has_plan` is
        /// the budget-only line. Always `false` for an early reminder.
        has_plan: bool,
        /// Days from today (Vietnam time) to the occasion.
        days_left: u32,
        occasion: OccasionKey,
    },
    /// A random gift suggestion for a plan (P51).
    Gift {
        /// The plan's key.
        occasion: OccasionKey,
        /// The caller has no gift budget for the plan yet: the cat asks for
        /// it first (P53), and `suggestion` is `None`.
        budget_required: bool,
        /// With a budget: the first gift of a new round, stored as the one
        /// being shown; `None` when nothing fits.
        suggestion: Option<GiftSuggestion>,
    },
}

/// Written by hand: the key holds a date or a plan id, and today plus
/// `days_left` can be the partner's birthday (P63), so neither is printed.
impl fmt::Debug for CatBubble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reminder {
                stage,
                prepared,
                has_plan,
                occasion,
                ..
            } => f
                .debug_struct("Reminder")
                .field("stage", stage)
                .field("prepared", prepared)
                .field("has_plan", has_plan)
                .field("occasion", occasion)
                .finish_non_exhaustive(),
            Self::Gift {
                occasion,
                budget_required,
                suggestion,
            } => f
                .debug_struct("Gift")
                .field("occasion", occasion)
                .field("budget_required", budget_required)
                .field("suggestion", suggestion)
                .finish(),
        }
    }
}
