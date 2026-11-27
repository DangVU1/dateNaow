//! The two questions the cat asks about partner notes (P25).

use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotePromptKind {
    /// After unlinking: "start over with your notes?"
    Refresh,
    /// After relinking, for someone who was linked before: "update your notes?"
    Update,
}

/// The text is neither `refresh` nor `update`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("unknown note prompt kind")]
pub struct ParseNotePromptKindError;

impl NotePromptKind {
    /// The value stored in `note_prompts.kind` and used on the API.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Refresh => "refresh",
            Self::Update => "update",
        }
    }
}

impl FromStr for NotePromptKind {
    type Err = ParseNotePromptKindError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "refresh" => Ok(Self::Refresh),
            "update" => Ok(Self::Update),
            _ => Err(ParseNotePromptKindError),
        }
    }
}

impl fmt::Display for NotePromptKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_through_its_text_form() {
        for kind in [NotePromptKind::Refresh, NotePromptKind::Update] {
            assert_eq!(kind.as_str().parse(), Ok(kind));
        }
        assert_eq!(
            "Refresh".parse::<NotePromptKind>(),
            Err(ParseNotePromptKindError)
        );
        assert_eq!("".parse::<NotePromptKind>(), Err(ParseNotePromptKindError));
    }
}
