//! Invite codes (P14, DECISIONS #19): `MEO-` plus 6 characters from a
//! 31-character alphabet without the look-alikes 0, 1, I, L and O.
//!
//! Codes are stored in plain uppercase form (P14). `Debug` prints
//! `InviteCode(***)` and there is no `Display`, so a code cannot end up in
//! logs by accident.

use std::fmt;

use rand::TryRng;
use rand::rngs::SysRng;

/// The characters a code is made of: digits 2-9 and A-Z without I, L and O.
const ALPHABET: &[u8; 31] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
/// Number of random characters after the prefix.
pub const INVITE_CODE_CHARS: usize = 6;
/// Prefix of the stored and displayed form.
const PREFIX: &str = "MEO-";
/// Random bytes at or above this value are dropped, so every character is
/// equally likely: 248 = 8 × 31.
const UNBIASED_LIMIT: u8 = 248;
/// Bytes read from the OS per round; 16 bytes give 6 accepted ones with
/// overwhelming probability.
const BYTES_PER_ROUND: usize = 16;

/// A well-formed code, always in its canonical `MEO-XXXXXX` form.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct InviteCode(String);

/// The input is not a code of the `MEO-XXXXXX` form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("invalid invite code format")]
pub struct InvalidInviteCode;

/// The operating system's random number generator failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("operating system random number generator failed")]
pub struct InviteCodeGenerationError;

impl InviteCode {
    /// A new random code. Fails only if the OS random number generator does,
    /// which callers report as an internal error instead of panicking.
    pub fn generate() -> Result<Self, InviteCodeGenerationError> {
        let mut code = String::with_capacity(PREFIX.len() + INVITE_CODE_CHARS);
        code.push_str(PREFIX);
        let mut picked = 0;
        let mut bytes = [0u8; BYTES_PER_ROUND];
        while picked < INVITE_CODE_CHARS {
            SysRng
                .try_fill_bytes(&mut bytes)
                .map_err(|_| InviteCodeGenerationError)?;
            for &byte in bytes.iter().filter(|&&b| b < UNBIASED_LIMIT) {
                if picked == INVITE_CODE_CHARS {
                    break;
                }
                code.push(char::from(ALPHABET[usize::from(byte % 31)]));
                picked += 1;
            }
        }
        Ok(Self(code))
    }

    /// Reads a code as a person types it (P14): spaces and `-` are ignored,
    /// case does not matter and the `MEO` prefix is optional, so
    /// `"meo 7k3qxd"`, `"7K3-QXD"` and `"MEO-7K3QXD"` are the same code. The
    /// alphabet has no `O`, so a leading `MEO` can never be part of the code.
    pub fn parse_user_input(raw: &str) -> Result<Self, InvalidInviteCode> {
        let compact: String = raw
            .chars()
            .filter(|&c| !c.is_whitespace() && !is_dash(c))
            .map(|c| c.to_ascii_uppercase())
            .collect();
        let body = compact.strip_prefix("MEO").unwrap_or(&compact);
        if body.len() != INVITE_CODE_CHARS || !body.bytes().all(is_code_char) {
            return Err(InvalidInviteCode);
        }
        Ok(Self(format!("{PREFIX}{body}")))
    }

    /// Accepts only the canonical form, as stored in `couple_invites.code`.
    pub fn from_stored(stored: &str) -> Result<Self, InvalidInviteCode> {
        match stored.strip_prefix(PREFIX) {
            Some(body) if body.len() == INVITE_CODE_CHARS && body.bytes().all(is_code_char) => {
                Ok(Self(stored.to_owned()))
            }
            _ => Err(InvalidInviteCode),
        }
    }

    /// The canonical form `MEO-XXXXXX`.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for InviteCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("InviteCode(***)")
    }
}

/// `-` and the Unicode dashes a phone keyboard or a copy-paste may produce:
/// U+2010 to U+2015 (hyphen, figure dash, en dash, em dash and others) and
/// U+2212 (minus sign).
fn is_dash(c: char) -> bool {
    matches!(c, '-' | '\u{2010}'..='\u{2015}' | '\u{2212}')
}

fn is_code_char(byte: u8) -> bool {
    ALPHABET.contains(&byte)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `^MEO-[2-9A-HJKMNP-Z]{6}$`, the CHECK of `couple_invites.code`.
    fn matches_db_check(code: &str) -> bool {
        let Some(body) = code.strip_prefix("MEO-") else {
            return false;
        };
        body.len() == 6
            && body.bytes().all(|b| {
                matches!(b, b'2'..=b'9' | b'A'..=b'H' | b'J' | b'K' | b'M' | b'N' | b'P'..=b'Z')
            })
    }

    #[test]
    fn alphabet_is_the_31_characters_of_decision_19() {
        assert_eq!(ALPHABET.len(), 31);
        for excluded in b"01ILO" {
            assert!(!ALPHABET.contains(excluded), "{}", char::from(*excluded));
        }
        assert_eq!(usize::from(UNBIASED_LIMIT), 8 * ALPHABET.len());
    }

    #[test]
    fn generated_code_matches_format() {
        for _ in 0..1000 {
            let code = InviteCode::generate().expect("OS RNG available");
            assert!(matches_db_check(code.as_str()), "{}", code.as_str());
            assert_eq!(InviteCode::from_stored(code.as_str()), Ok(code.clone()));
            assert_eq!(InviteCode::parse_user_input(code.as_str()), Ok(code));
        }
    }

    #[test]
    fn parse_accepts_lowercase_spaces_dashes_and_missing_prefix() {
        let expected = InviteCode::from_stored("MEO-7K3QXD").expect("canonical");
        for input in [
            "meo 7k3qxd",
            "7K3-QXD",
            "MEO-7K3QXD",
            "7k3qxd",
            "  MEO7K3QXD\n",
            "m e o - 7 k 3 - q x d",
            "MEO--7K3QXD",
        ] {
            assert_eq!(
                InviteCode::parse_user_input(input),
                Ok(expected.clone()),
                "{input:?}"
            );
        }
        assert_eq!(expected.as_str(), "MEO-7K3QXD");
    }

    #[test]
    fn parse_ignores_unicode_dashes() {
        let expected = InviteCode::from_stored("MEO-7K3QXD").expect("canonical");
        for dash in [
            '\u{2010}', '\u{2011}', '\u{2012}', '\u{2013}', '\u{2014}', '\u{2015}', '\u{2212}',
        ] {
            let input = format!("MEO{dash}7K3{dash}QXD");
            assert_eq!(
                InviteCode::parse_user_input(&input),
                Ok(expected.clone()),
                "{input:?}"
            );
        }
        // Other punctuation is still rejected.
        assert_eq!(
            InviteCode::parse_user_input("MEO\u{2016}7K3QXD"),
            Err(InvalidInviteCode)
        );
    }

    #[test]
    fn parse_rejects_ambiguous_letters_and_wrong_length() {
        for input in [
            "MEO-7K3QX0",
            "MEO-7K3QX",
            "MEO-7K3QXDD",
            "MEO-7K3QXO",
            "MEO-7K3QXI",
            "MEO-7K3QX1",
            "MEO-7K3QXL",
            "",
            "MEO",
            "MEO-",
            "MEOMEO7K3QXD",
            "MEO_7K3QXD",
            "MEO-7K3QXĐ",
            "MEO-7K3QX\u{FF24}", // fullwidth D
        ] {
            assert_eq!(
                InviteCode::parse_user_input(input),
                Err(InvalidInviteCode),
                "{input:?}"
            );
        }
    }

    #[test]
    fn from_stored_accepts_only_the_canonical_form() {
        assert!(InviteCode::from_stored("MEO-7K3QXD").is_ok());
        for stored in [
            "meo-7k3qxd",
            "7K3QXD",
            "MEO7K3QXD",
            "MEO-7K3QX0",
            "MEO-7K3QXDD",
        ] {
            assert_eq!(
                InviteCode::from_stored(stored),
                Err(InvalidInviteCode),
                "{stored:?}"
            );
        }
    }

    #[test]
    fn debug_hides_code() {
        let code = InviteCode::generate().expect("OS RNG available");
        let debug = format!("{code:?}");
        assert_eq!(debug, "InviteCode(***)");
        assert!(!debug.contains(code.as_str()));
    }

    #[test]
    fn two_generated_codes_usually_differ() {
        // 887 million codes: 20 draws repeat with probability below 1e-6.
        let codes: std::collections::HashSet<_> = (0..20)
            .map(|_| InviteCode::generate().expect("OS RNG available"))
            .collect();
        assert_eq!(codes.len(), 20);
    }
}
