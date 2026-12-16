use std::fmt;

/// Facts from the author's own notes.
///
/// `Debug` is written by hand: it never prints the birthday (private to the
/// author, and never logged).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PartnerFacts {
    /// `(day, month)` of the partner's birthday; the year is not needed.
    pub birthday: Option<(u32, u32)>,
    /// The author has at least one note (O11).
    pub has_notes: bool,
}

impl fmt::Debug for PartnerFacts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PartnerFacts")
            .field("birthday", &self.birthday.is_some())
            .field("has_notes", &self.has_notes)
            .finish()
    }
}
