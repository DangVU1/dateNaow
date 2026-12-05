use std::fmt;

use crate::shared::text::clean_user_line;

/// Longest nickname, in Unicode characters (DECISIONS #34). Matches the
/// `char_length` CHECK on `couple_members.partner_nickname`.
pub const MAX_NICKNAME_CHARS: usize = 30;

/// The nickname is longer than `MAX_NICKNAME_CHARS` after cleaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("partner nickname is too long")]
pub struct NicknameTooLong;

/// The private nickname a member gives their partner, for example "Gấu"
/// (DECISIONS #34): NFC, without zero-width spaces and BOMs, trimmed, every
/// run of whitespace collapsed to one space (`clean_user_line`), 1-30
/// characters. Only its author ever sees it.
#[derive(Clone, PartialEq, Eq)]
pub struct PartnerNickname(String);

impl PartnerNickname {
    /// `Ok(None)` when nothing visible is left after cleaning: an empty or
    /// blank nickname clears it. `NicknameTooLong` above 30 characters,
    /// counted after cleaning like PostgreSQL's `char_length`.
    pub fn parse(raw: &str) -> Result<Option<Self>, NicknameTooLong> {
        let nickname = clean_user_line(raw);
        if nickname.is_empty() {
            return Ok(None);
        }
        if nickname.chars().count() > MAX_NICKNAME_CHARS {
            return Err(NicknameTooLong);
        }
        Ok(Some(Self(nickname)))
    }

    /// A nickname read back from storage, taken as stored: the database
    /// `CHECK` keeps it 1-30 characters, and a later change of the cleaning
    /// rules must not turn old nicknames into errors (same pattern as
    /// `CustomPlace::from_stored`). Only for the repository's read path.
    pub fn from_stored(stored: String) -> Self {
        Self(stored)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

/// Written by hand so the nickname, which the user wrote, is never printed.
impl fmt::Debug for PartnerNickname {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PartnerNickname({} chars)", self.0.chars().count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(raw: &str) -> Option<String> {
        PartnerNickname::parse(raw)
            .expect("not too long")
            .map(PartnerNickname::into_string)
    }

    #[test]
    fn cleans_like_other_user_lines() {
        assert_eq!(parsed("  Gấu\t\u{200B}con \n").as_deref(), Some("Gấu con"));
        // NFD "ữ" is composed.
        assert_eq!(parsed("u\u{031B}\u{0303}").as_deref(), Some("ữ"));
        let family = "👨\u{200D}👩\u{200D}👧";
        assert_eq!(parsed(family).as_deref(), Some(family));
    }

    #[test]
    fn blank_after_cleaning_is_none() {
        for raw in ["", "   ", "\u{200B}", " \u{FEFF} \n\t"] {
            assert_eq!(parsed(raw), None, "{raw:?}");
        }
    }

    #[test]
    fn counts_characters_after_cleaning() {
        let max = "ữ".repeat(MAX_NICKNAME_CHARS);
        assert_eq!(parsed(&max), Some(max.clone()));
        assert_eq!(parsed(&format!("  {max}  ")), Some(max.clone()));
        // 90 code points in NFD, 30 characters once composed.
        let nfd = "u\u{031B}\u{0303}".repeat(MAX_NICKNAME_CHARS);
        assert_eq!(parsed(&nfd), Some(max));
        assert_eq!(
            PartnerNickname::parse(&"ữ".repeat(MAX_NICKNAME_CHARS + 1)),
            Err(NicknameTooLong)
        );
    }

    #[test]
    fn debug_hides_the_text() {
        let nickname = PartnerNickname::parse("Gấu").expect("valid").expect("some");
        assert_eq!(format!("{nickname:?}"), "PartnerNickname(3 chars)");
    }
}
