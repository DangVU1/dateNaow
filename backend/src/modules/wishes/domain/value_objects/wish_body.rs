use std::fmt;

use crate::modules::wishes::domain::{FieldErrors, field_error};
use crate::shared::text::clean_user_line;

/// Longest wish, in Unicode characters (P21).
pub const MAX_WISH_CHARS: usize = 200;

/// The text of one wish: one line, NFC, without zero-width spaces and BOMs,
/// trimmed, every run of whitespace (newlines too) collapsed to one space,
/// 1-200 characters (P21, DECISIONS #26).
#[derive(Clone, PartialEq, Eq)]
pub struct WishBody(String);

impl WishBody {
    /// `{"body": ["required"]}` when nothing visible is left,
    /// `{"body": ["too_long"]}` above 200 characters after cleaning.
    pub fn parse(raw: &str) -> Result<Self, FieldErrors> {
        let body = clean_user_line(raw);
        if body.is_empty() {
            return Err(field_error("body", "required"));
        }
        if body.chars().count() > MAX_WISH_CHARS {
            return Err(field_error("body", "too_long"));
        }
        Ok(Self(body))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Written by hand so the wish text is never printed.
impl fmt::Debug for WishBody {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "WishBody({} chars)", self.0.chars().count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wish_body_turns_newlines_into_spaces() {
        let body =
            WishBody::parse("  rất muốn\r\nnến thơm\n\n\ttầm   300k \u{3000}").expect("valid");
        assert_eq!(body.as_str(), "rất muốn nến thơm tầm 300k");

        // 200 characters of Vietnamese are fine even though they take more bytes.
        let max = "ữ".repeat(MAX_WISH_CHARS);
        assert_eq!(WishBody::parse(&max).expect("200 chars").as_str(), max);
        // Whitespace that collapses brings a long input back under the limit.
        let spaced = format!("{}{}{}", "a".repeat(100), "\n".repeat(50), "b".repeat(99));
        assert_eq!(WishBody::parse(&spaced).expect("valid").as_str().len(), 200);
    }

    #[test]
    fn wish_body_rejects_201_chars() {
        assert_eq!(
            WishBody::parse(&"ữ".repeat(MAX_WISH_CHARS + 1)),
            Err(field_error("body", "too_long"))
        );
    }

    #[test]
    fn wish_body_rejects_blank() {
        for raw in ["", "   ", "\n\t \r\n", "\u{200B}", " \u{FEFF} \u{200B}\n"] {
            assert_eq!(WishBody::parse(raw), Err(field_error("body", "required")));
        }
    }

    #[test]
    fn nfd_input_is_stored_as_nfc_and_counted_after_composing() {
        // 200 × "ữ" in NFD is 600 code points, but 200 characters once composed.
        let nfd = "u\u{031B}\u{0303}".repeat(MAX_WISH_CHARS);
        let body = WishBody::parse(&nfd).expect("200 composed chars");
        assert_eq!(body.as_str(), "ữ".repeat(MAX_WISH_CHARS));
    }

    #[test]
    fn debug_hides_the_text() {
        let debug = format!("{:?}", WishBody::parse("bí mật").expect("valid"));
        assert_eq!(debug, "WishBody(6 chars)");
    }
}
