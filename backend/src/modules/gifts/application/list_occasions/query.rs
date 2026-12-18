use std::fmt;

use chrono::NaiveDate;

use crate::modules::gifts::domain::{Holiday, OccasionKey, OccasionKind};
use crate::shared::actor::Actor;

#[derive(Debug, Clone, Copy)]
pub struct ListOccasionsQuery {
    pub actor: Actor,
}

/// The kind of a calendar occasion: a plan or a casual date is never one,
/// so the list cannot carry them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarKind {
    Holiday(Holiday),
    Birthday,
    Anniversary,
}

impl CalendarKind {
    /// `None` for a plan or a casual date.
    pub fn of(kind: OccasionKind) -> Option<Self> {
        match kind {
            OccasionKind::Holiday(holiday) => Some(Self::Holiday(holiday)),
            OccasionKind::Birthday => Some(Self::Birthday),
            OccasionKind::Anniversary => Some(Self::Anniversary),
            OccasionKind::Plan(_) | OccasionKind::Casual => None,
        }
    }
}

/// One calendar occasion of the user.
#[derive(Clone, PartialEq, Eq)]
pub struct OccasionItem {
    /// The calendar key, also when a plan falls on its day (the budget is
    /// then the plan's, P49).
    pub key: OccasionKey,
    pub kind: CalendarKind,
    pub date: NaiveDate,
    /// Days from today (Vietnam time) to `date`, 0 on the day.
    pub days_left: i64,
    /// The user's own budget: the first plan on that day (P49), else the
    /// occasion's.
    pub my_budget_vnd: Option<i64>,
}

/// Written by hand: the key and the date can be the partner's birthday,
/// and the budget is private (P63).
impl fmt::Debug for OccasionItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OccasionItem")
            .field("kind", &self.kind)
            .field("has_budget", &self.my_budget_vnd.is_some())
            .finish_non_exhaustive()
    }
}
