//! What an occasion is (P49): a holiday, the partner's birthday, the
//! couple's anniversary, one date plan, or a casual date.

use std::fmt;

use uuid::Uuid;

use super::holiday::Holiday;

/// The kind of an occasion. A plan occasion carries the plan id.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum OccasionKind {
    Holiday(Holiday),
    /// The partner's birthday, from the giver's own notes.
    Birthday,
    /// The couple's anniversary, while linked.
    Anniversary,
    /// One date plan the giver can see.
    Plan(Uuid),
    /// A casual date not tied to a plan, for one day.
    Casual,
}

impl OccasionKind {
    /// The key prefix: the holiday code, `birthday`, `anniversary`, `plan`
    /// or `casual`. Never contains a date or an id.
    pub fn name(self) -> &'static str {
        match self {
            Self::Holiday(holiday) => holiday.as_str(),
            Self::Birthday => "birthday",
            Self::Anniversary => "anniversary",
            Self::Plan(_) => "plan",
            Self::Casual => "casual",
        }
    }
}

/// Written by hand: a plan kind holds the plan id, part of the occasion key
/// that must not reach logs (P63), so only the name is printed.
impl fmt::Debug for OccasionKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}
