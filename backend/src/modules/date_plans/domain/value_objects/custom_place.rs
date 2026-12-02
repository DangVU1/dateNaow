//! A place typed in by hand in the chat or when confirming a surprise plan
//! (P35): name 1-100 and address 1-200 characters, one line each, cleaned
//! like other user text (DECISIONS #26).

use std::fmt;

use crate::modules::date_plans::domain::FieldErrors;
use crate::shared::text::clean_user_line;

pub const MAX_CUSTOM_NAME_CHARS: usize = 100;
pub const MAX_CUSTOM_ADDRESS_CHARS: usize = 200;

/// A cleaned custom place.
#[derive(Clone, PartialEq, Eq)]
pub struct CustomPlace {
    name: String,
    address: String,
}

impl CustomPlace {
    /// Both fields are cleaned and checked; every failing field is
    /// reported: `custom_name` / `custom_address` with `required` (nothing
    /// visible left) or `too_long` (counted in characters after cleaning).
    pub fn parse(name: &str, address: &str) -> Result<Self, FieldErrors> {
        let mut errors = FieldErrors::new();
        let name = checked(name, "custom_name", MAX_CUSTOM_NAME_CHARS, &mut errors);
        let address = checked(
            address,
            "custom_address",
            MAX_CUSTOM_ADDRESS_CHARS,
            &mut errors,
        );
        if errors.is_empty() {
            Ok(Self { name, address })
        } else {
            Err(errors)
        }
    }

    /// A row read back from storage, taken as stored: the database `CHECK`s
    /// keep both lengths, and a later change of the cleaning rules must not
    /// make old chat lines unreadable (same pattern as
    /// `InviteCode::from_stored`, DECISIONS #27). Only for the repository's
    /// read path.
    pub fn from_stored(name: String, address: String) -> Self {
        Self { name, address }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn address(&self) -> &str {
        &self.address
    }
}

fn checked(raw: &str, field: &str, max: usize, errors: &mut FieldErrors) -> String {
    let clean = clean_user_line(raw);
    let code = if clean.is_empty() {
        Some("required")
    } else if clean.chars().count() > max {
        Some("too_long")
    } else {
        None
    };
    if let Some(code) = code {
        errors.insert(field.to_owned(), vec![code.to_owned()]);
    }
    clean
}

/// Written by hand so the text is never printed (P43).
impl fmt::Debug for CustomPlace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CustomPlace(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(errors: &FieldErrors, field: &str) -> Vec<String> {
        errors.get(field).cloned().unwrap_or_default()
    }

    #[test]
    fn custom_place_is_cleaned_and_length_checked() {
        let place =
            CustomPlace::parse("  Quán\n nhà\u{200B}  bà Tư ", "\t12  Lê Lợi\r\n").expect("valid");
        assert_eq!(place.name(), "Quán nhà bà Tư");
        assert_eq!(place.address(), "12 Lê Lợi");

        // Limits are counted in composed characters (NFD input).
        let name = "u\u{031B}\u{0303}".repeat(MAX_CUSTOM_NAME_CHARS);
        let address = "ữ".repeat(MAX_CUSTOM_ADDRESS_CHARS);
        let place = CustomPlace::parse(&name, &address).expect("at the limits");
        assert_eq!(place.name().chars().count(), MAX_CUSTOM_NAME_CHARS);

        let errors = CustomPlace::parse(
            &"a".repeat(MAX_CUSTOM_NAME_CHARS + 1),
            &"b".repeat(MAX_CUSTOM_ADDRESS_CHARS + 1),
        )
        .expect_err("too long");
        assert_eq!(codes(&errors, "custom_name"), ["too_long"]);
        assert_eq!(codes(&errors, "custom_address"), ["too_long"]);

        let errors = CustomPlace::parse(" \u{FEFF} ", "1 A").expect_err("blank name");
        assert_eq!(codes(&errors, "custom_name"), ["required"]);
        assert!(!errors.contains_key("custom_address"));
        let errors = CustomPlace::parse("Nhà", "\n").expect_err("blank address");
        assert_eq!(codes(&errors, "custom_address"), ["required"]);
    }

    #[test]
    fn from_stored_trusts_the_stored_text() {
        // Stored text is taken as is: a later change of the cleaning rules
        // must not make old chat lines unreadable.
        let place = CustomPlace::from_stored("Quán  cũ".to_owned(), "1  A".to_owned());
        assert_eq!(place.name(), "Quán  cũ");
        assert_eq!(place.address(), "1  A");
    }

    #[test]
    fn debug_hides_the_text() {
        let debug = format!("{:?}", CustomPlace::parse("Bí mật", "1 A").expect("valid"));
        assert_eq!(debug, "CustomPlace(..)");
    }
}
