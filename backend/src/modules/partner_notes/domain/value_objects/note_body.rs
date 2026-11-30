use std::fmt;

use crate::modules::partner_notes::domain::{FieldErrors, field_error};
use crate::shared::text::clean_user_line;

/// Longest note, in Unicode characters (P21).
pub const MAX_NOTE_CHARS: usize = 500;

/// The text of one note: NFC, without zero-width spaces and BOMs, trimmed,
/// every run of whitespace (newlines too) collapsed to one space, 1-500
/// characters (P21, DECISIONS #26).
#[derive(Clone, PartialEq, Eq)]
pub struct NoteBody(String);

impl NoteBody {
    /// `{"body": ["required"]}` when nothing visible is left,
    /// `{"body": ["too_long"]}` above 500 characters after cleaning.
    pub fn parse(raw: &str) -> Result<Self, FieldErrors> {
        let body = clean_user_line(raw);
        if body.is_empty() {
            return Err(field_error("body", "required"));
        }
        if body.chars().count() > MAX_NOTE_CHARS {
            return Err(field_error("body", "too_long"));
        }
        Ok(Self(body))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Written by hand so the note text is never printed.
impl fmt::Debug for NoteBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "NoteBody({} chars)", self.0.chars().count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_body_collapses_whitespace_and_counts_chars() {
        let body = NoteBody::parse("  Thích\tnến   thơm\r\n\nvà trà sữa \u{3000}").expect("valid");
        assert_eq!(body.as_str(), "Thích nến thơm và trà sữa");

        // 500 characters of Vietnamese are fine even though they take more bytes.
        let max = "ữ".repeat(MAX_NOTE_CHARS);
        assert_eq!(NoteBody::parse(&max).expect("500 chars").as_str(), max);
        // Whitespace that collapses brings a long input back under the limit.
        let spaced = format!("{}{}{}", "a".repeat(250), " ".repeat(100), "b".repeat(249));
        assert_eq!(NoteBody::parse(&spaced).expect("valid").as_str().len(), 500);
    }

    #[test]
    fn note_body_rejects_501_chars() {
        assert_eq!(
            NoteBody::parse(&"ữ".repeat(MAX_NOTE_CHARS + 1)),
            Err(field_error("body", "too_long"))
        );
    }

    #[test]
    fn nfd_input_is_stored_as_nfc_and_counted_after_composing() {
        // 500 × "ữ" in NFD is 1500 code points, but 500 characters once composed.
        let nfd = "u\u{031B}\u{0303}".repeat(MAX_NOTE_CHARS);
        let body = NoteBody::parse(&nfd).expect("500 composed chars");
        assert_eq!(body.as_str(), "ữ".repeat(MAX_NOTE_CHARS));
        assert_eq!(body.as_str().chars().count(), MAX_NOTE_CHARS);
    }

    #[test]
    fn zero_width_space_alone_is_required() {
        for raw in ["\u{200B}", " \u{FEFF} \u{200B}\n"] {
            assert_eq!(NoteBody::parse(raw), Err(field_error("body", "required")));
        }
    }

    #[test]
    fn zwj_emoji_is_kept() {
        let family = "Thích 👨\u{200D}👩\u{200D}👧";
        assert_eq!(NoteBody::parse(family).expect("valid").as_str(), family);
    }

    #[test]
    fn blank_note_body_is_required() {
        for raw in ["", "   ", "\n\t \n"] {
            assert_eq!(NoteBody::parse(raw), Err(field_error("body", "required")));
        }
    }

    #[test]
    fn debug_hides_the_text() {
        let debug = format!("{:?}", NoteBody::parse("bí mật").expect("valid"));
        assert_eq!(debug, "NoteBody(6 chars)");
    }
}
