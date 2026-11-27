//! A dictionary entry (P19) and its validation rules.
//!
//! Rules: `gift_name` is present exactly when the kind is `gift` (NFC,
//! trimmed, 1-60 characters, no control characters such as newlines); `replacement` is present exactly when the kind is
//! `alias`; tags are allowed only on `gift` and `context`, at most 10, each a
//! [`Phrase`]. An alias phrase is a single syllable, because the analyser
//! replaces teencode one token at a time. A blank `gift_name` or
//! `replacement` counts as absent.

use std::collections::BTreeMap;

use unicode_normalization::UnicodeNormalization;
use uuid::Uuid;

use super::phrase::{Phrase, PhraseError};
use crate::modules::text_analysis::domain::enums::keyword_kind::KeywordKind;

/// Longest gift name, in characters (matches the `keywords.gift_name` CHECK).
pub const MAX_GIFT_NAME_CHARS: usize = 60;
/// Most tags on one keyword.
pub const MAX_TAGS: usize = 10;

/// Field name to the list of error codes for that field. Same shape as
/// `shared::error::FieldErrors`, defined here so the domain does not depend
/// on the HTTP error module (which uses Axum).
pub type FieldErrors = BTreeMap<String, Vec<String>>;

/// A validated keyword not stored yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewKeyword {
    pub kind: KeywordKind,
    pub phrase: Phrase,
    pub gift_name: Option<String>,
    /// Normalised tags, without duplicates, in the order given.
    pub tags: Vec<String>,
    pub replacement: Option<Phrase>,
}

/// A dictionary entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keyword {
    pub id: Uuid,
    pub kind: KeywordKind,
    pub phrase: Phrase,
    pub gift_name: Option<String>,
    pub tags: Vec<String>,
    pub replacement: Option<Phrase>,
}

impl NewKeyword {
    /// Validates raw input; every failing field is reported with its codes.
    pub fn validate(
        kind: KeywordKind,
        phrase: &str,
        gift_name: Option<&str>,
        tags: &[String],
        replacement: Option<&str>,
    ) -> Result<Self, FieldErrors> {
        let mut errors = FieldErrors::new();

        let phrase = match Phrase::parse(phrase) {
            Ok(p) if kind == KeywordKind::Alias && p.word_count() > 1 => {
                push(&mut errors, "phrase", PhraseError::TooManyWords.code());
                None
            }
            Ok(p) => Some(p),
            Err(e) => {
                push(&mut errors, "phrase", e.code());
                None
            }
        };

        let gift_name: Option<String> = gift_name
            .map(|raw| raw.nfc().collect::<String>().trim().to_owned())
            .filter(|s| !s.is_empty());
        let gift_name = match (kind == KeywordKind::Gift, gift_name) {
            (true, None) => {
                push(&mut errors, "gift_name", "required");
                None
            }
            (true, Some(name)) if name.chars().any(char::is_control) => {
                push(&mut errors, "gift_name", "invalid");
                None
            }
            (true, Some(name)) if name.chars().count() > MAX_GIFT_NAME_CHARS => {
                push(&mut errors, "gift_name", "too_long");
                None
            }
            (true, Some(name)) => Some(name),
            (false, Some(_)) => {
                push(&mut errors, "gift_name", "not_allowed");
                None
            }
            (false, None) => None,
        };

        let mut parsed_tags: Vec<String> = Vec::new();
        if !kind.takes_tags() {
            if !tags.is_empty() {
                push(&mut errors, "tags", "not_allowed");
            }
        } else if tags.len() > MAX_TAGS {
            push(&mut errors, "tags", "too_many");
        } else {
            for raw in tags {
                match Phrase::parse(raw) {
                    Ok(tag) => {
                        let tag = tag.into_string();
                        if !parsed_tags.contains(&tag) {
                            parsed_tags.push(tag);
                        }
                    }
                    Err(e) => push(&mut errors, "tags", e.code()),
                }
            }
        }

        let replacement = replacement.map(str::trim).filter(|s| !s.is_empty());
        let replacement = match (kind == KeywordKind::Alias, replacement) {
            (true, None) => {
                push(&mut errors, "replacement", "required");
                None
            }
            (true, Some(raw)) => match Phrase::parse(raw) {
                Ok(p) => Some(p),
                Err(e) => {
                    push(&mut errors, "replacement", e.code());
                    None
                }
            },
            (false, Some(_)) => {
                push(&mut errors, "replacement", "not_allowed");
                None
            }
            (false, None) => None,
        };

        match phrase {
            Some(phrase) if errors.is_empty() => Ok(Self {
                kind,
                phrase,
                gift_name,
                tags: parsed_tags,
                replacement,
            }),
            _ => Err(errors),
        }
    }

    pub fn with_id(self, id: Uuid) -> Keyword {
        Keyword {
            id,
            kind: self.kind,
            phrase: self.phrase,
            gift_name: self.gift_name,
            tags: self.tags,
            replacement: self.replacement,
        }
    }
}

impl Keyword {
    /// Validates raw input (see [`NewKeyword::validate`]) for an entry with a
    /// known id, e.g. one loaded from the database.
    pub fn validate(
        id: Uuid,
        kind: KeywordKind,
        phrase: &str,
        gift_name: Option<&str>,
        tags: &[String],
        replacement: Option<&str>,
    ) -> Result<Self, FieldErrors> {
        NewKeyword::validate(kind, phrase, gift_name, tags, replacement).map(|k| k.with_id(id))
    }
}

/// Adds `code` to `field` once.
fn push(errors: &mut FieldErrors, field: &str, code: &str) {
    let codes = errors.entry(field.to_owned()).or_default();
    if !codes.iter().any(|c| c == code) {
        codes.push(code.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(items: &[&str]) -> Vec<String> {
        items.iter().map(|t| (*t).to_owned()).collect()
    }

    fn codes<'a>(errors: &'a FieldErrors, field: &str) -> Vec<&'a str> {
        errors
            .get(field)
            .map(|c| c.iter().map(String::as_str).collect())
            .unwrap_or_default()
    }

    #[test]
    fn valid_gift_is_normalised() {
        let id = Uuid::from_u128(7);
        let k = Keyword::validate(
            id,
            KeywordKind::Gift,
            " Nến  Thơm ",
            Some("  Nến thơm "),
            &tags(&["Thư giãn", "mùi hương", "thư  giãn"]),
            None,
        )
        .expect("valid gift");
        assert_eq!(k.id, id);
        assert_eq!(k.kind, KeywordKind::Gift);
        assert_eq!(k.phrase.as_str(), "nến thơm");
        assert_eq!(k.gift_name.as_deref(), Some("Nến thơm"));
        assert_eq!(k.tags, ["thư giãn", "mùi hương"]);
        assert_eq!(k.replacement, None);
    }

    #[test]
    fn keyword_validate_requires_gift_name_for_gift() {
        let err = Keyword::validate(Uuid::nil(), KeywordKind::Gift, "son", None, &[], None)
            .expect_err("gift without name");
        assert_eq!(codes(&err, "gift_name"), ["required"]);

        let err = Keyword::validate(
            Uuid::nil(),
            KeywordKind::Gift,
            "son",
            Some("   "),
            &[],
            None,
        )
        .expect_err("gift with blank name");
        assert_eq!(codes(&err, "gift_name"), ["required"]);

        let long_name = "a".repeat(MAX_GIFT_NAME_CHARS + 1);
        let err = Keyword::validate(
            Uuid::nil(),
            KeywordKind::Gift,
            "son",
            Some(&long_name),
            &[],
            None,
        )
        .expect_err("gift name too long");
        assert_eq!(codes(&err, "gift_name"), ["too_long"]);

        let err = Keyword::validate(
            Uuid::nil(),
            KeywordKind::Context,
            "mệt",
            Some("Mệt"),
            &[],
            None,
        )
        .expect_err("gift name on context");
        assert_eq!(codes(&err, "gift_name"), ["not_allowed"]);
    }

    #[test]
    fn keyword_validate_rejects_tags_on_negation() {
        let err = Keyword::validate(
            Uuid::nil(),
            KeywordKind::Negation,
            "không",
            None,
            &tags(&["thư giãn"]),
            None,
        )
        .expect_err("tags on negation");
        assert_eq!(codes(&err, "tags"), ["not_allowed"]);
        assert!(!err.contains_key("phrase"));
    }

    #[test]
    fn tags_are_limited_and_validated_as_phrases() {
        let eleven: Vec<String> = (0..=MAX_TAGS)
            .map(|i| format!("thẻ {}", "a".repeat(i + 1)))
            .collect();
        let err = Keyword::validate(
            Uuid::nil(),
            KeywordKind::Context,
            "mệt",
            None,
            &eleven,
            None,
        )
        .expect_err("too many tags");
        assert_eq!(codes(&err, "tags"), ["too_many"]);

        let err = Keyword::validate(
            Uuid::nil(),
            KeywordKind::Context,
            "mệt",
            None,
            &tags(&["top 10", ""]),
            None,
        )
        .expect_err("bad tags");
        assert_eq!(codes(&err, "tags"), ["has_digits", "required"]);
    }

    #[test]
    fn alias_requires_a_one_syllable_phrase_and_a_replacement() {
        let k = Keyword::validate(
            Uuid::nil(),
            KeywordKind::Alias,
            "NY",
            None,
            &[],
            Some("Người  yêu"),
        )
        .expect("valid alias");
        assert_eq!(
            k.replacement.as_ref().map(Phrase::as_str),
            Some("người yêu")
        );

        let err = Keyword::validate(Uuid::nil(), KeywordKind::Alias, "ny", None, &[], None)
            .expect_err("alias without replacement");
        assert_eq!(codes(&err, "replacement"), ["required"]);

        let err = Keyword::validate(
            Uuid::nil(),
            KeywordKind::Alias,
            "người iu",
            None,
            &[],
            Some("người yêu"),
        )
        .expect_err("two-syllable alias");
        assert_eq!(codes(&err, "phrase"), ["too_many_words"]);

        let err = Keyword::validate(
            Uuid::nil(),
            KeywordKind::Stopword,
            "mình",
            None,
            &[],
            Some("tôi"),
        )
        .expect_err("replacement on stopword");
        assert_eq!(codes(&err, "replacement"), ["not_allowed"]);
    }

    #[test]
    fn phrase_errors_are_reported_on_the_phrase_field() {
        let err = Keyword::validate(Uuid::nil(), KeywordKind::Stopword, "  ", None, &[], None)
            .expect_err("empty phrase");
        assert_eq!(codes(&err, "phrase"), ["required"]);
    }

    #[test]
    fn gift_name_is_nfc_and_rejects_control_characters() {
        let nfd = "Ne\u{0302}\u{0301}n tho\u{031b}m";
        let k = Keyword::validate(Uuid::nil(), KeywordKind::Gift, "nến", Some(nfd), &[], None)
            .expect("valid gift");
        assert_eq!(k.gift_name.as_deref(), Some("Nến thơm"));

        // 60 characters in NFC, more in NFD: accepted.
        let at_limit_nfd = "e\u{0302}\u{0301}".repeat(MAX_GIFT_NAME_CHARS);
        assert!(
            Keyword::validate(
                Uuid::nil(),
                KeywordKind::Gift,
                "nến",
                Some(&at_limit_nfd),
                &[],
                None
            )
            .is_ok()
        );

        for name in ["Nến\nthơm", "Nến\tthơm", "Son\u{0007}"] {
            let err =
                Keyword::validate(Uuid::nil(), KeywordKind::Gift, "son", Some(name), &[], None)
                    .expect_err("control character");
            assert_eq!(codes(&err, "gift_name"), ["invalid"], "{name:?}");
        }
    }

    #[test]
    fn new_keyword_takes_an_id() {
        let new = NewKeyword::validate(KeywordKind::Intensity, "Rất muốn", None, &[], None)
            .expect("valid intensity");
        let k = new.clone().with_id(Uuid::from_u128(3));
        assert_eq!(k.id, Uuid::from_u128(3));
        assert_eq!(k.phrase, new.phrase);
    }
}
