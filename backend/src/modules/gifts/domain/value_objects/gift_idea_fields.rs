//! The admin-editable fields of a gift idea and their rules (P56).
//!
//! Name 1-60 characters (one line, cleaned like other user text). Gift type
//! optional, NFC and trimmed, 1-60 characters, no control characters (like
//! the dictionary `gift_name`). Prices 0-100 000 000 VND with min ≤ max. At
//! most 10 tags, each a dictionary [`Phrase`], stored normalised and without
//! duplicates. Occasions from the nine [`OccasionTag`] codes, without
//! duplicates.

use unicode_normalization::UnicodeNormalization;

use crate::modules::gifts::domain::{FieldErrors, OccasionTag};
use crate::modules::text_analysis::domain::Phrase;
use crate::modules::text_analysis::domain::services::normalize::{normalize, strip_accents};
use crate::shared::text::clean_user_line;

/// Longest idea name, in characters.
pub const MAX_NAME_CHARS: usize = 60;
/// Longest gift type, in characters (as the dictionary `gift_name`).
pub const MAX_GIFT_TYPE_CHARS: usize = 60;
/// Highest price, in VND.
pub const MAX_PRICE_VND: i64 = 100_000_000;
/// Most tags on one idea.
pub const MAX_TAGS: usize = 10;

/// Raw gift idea fields as received from the admin, before validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftIdeaInput {
    pub name: String,
    /// A dictionary gift type name such as "Nến thơm"; blank means none.
    pub gift_type: Option<String>,
    pub price_min_vnd: i64,
    pub price_max_vnd: i64,
    pub tags: Vec<String>,
    /// Occasion codes (P56).
    pub occasions: Vec<String>,
}

/// Validated gift idea fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiftIdeaFields {
    pub name: String,
    pub gift_type: Option<String>,
    pub price_min_vnd: i64,
    pub price_max_vnd: i64,
    /// Normalised tags, without duplicates, in the order given.
    pub tags: Vec<String>,
    /// Without duplicates, in the order given.
    pub occasions: Vec<OccasionTag>,
}

impl GiftIdeaFields {
    /// Validates every field and reports all failing fields with their codes:
    /// `required`, `too_long`, `invalid`, `out_of_range`, `min_above_max`,
    /// `too_many_tags`, `invalid_tag`, `invalid_occasion`.
    pub fn validate(input: &GiftIdeaInput) -> Result<Self, FieldErrors> {
        let mut errors = FieldErrors::new();

        let name = clean_user_line(&input.name);
        if name.is_empty() {
            push(&mut errors, "name", "required");
        } else if name.chars().any(char::is_control) {
            // `clean_user_line` keeps control characters such as U+0000,
            // which PostgreSQL `TEXT` rejects: answer 422, not 500.
            push(&mut errors, "name", "invalid");
        } else if name.chars().count() > MAX_NAME_CHARS {
            push(&mut errors, "name", "too_long");
        }

        let gift_type = input
            .gift_type
            .as_deref()
            .map(|raw| raw.nfc().collect::<String>().trim().to_owned())
            .filter(|t| !t.is_empty());
        if let Some(t) = &gift_type {
            if t.chars().any(char::is_control) {
                push(&mut errors, "gift_type", "invalid");
            } else if t.chars().count() > MAX_GIFT_TYPE_CHARS {
                push(&mut errors, "gift_type", "too_long");
            }
        }

        let price_range = 0..=MAX_PRICE_VND;
        let min_ok = price_range.contains(&input.price_min_vnd);
        let max_ok = price_range.contains(&input.price_max_vnd);
        if !min_ok {
            push(&mut errors, "price_min_vnd", "out_of_range");
        }
        if !max_ok {
            push(&mut errors, "price_max_vnd", "out_of_range");
        }
        if min_ok && max_ok && input.price_min_vnd > input.price_max_vnd {
            push(&mut errors, "price_max_vnd", "min_above_max");
        }

        let mut tags: Vec<String> = Vec::new();
        if input.tags.len() > MAX_TAGS {
            push(&mut errors, "tags", "too_many_tags");
        } else {
            for raw in &input.tags {
                match Phrase::parse(raw) {
                    Ok(tag) => {
                        let tag = tag.into_string();
                        if !tags.contains(&tag) {
                            tags.push(tag);
                        }
                    }
                    Err(_) => push(&mut errors, "tags", "invalid_tag"),
                }
            }
        }

        let mut occasions: Vec<OccasionTag> = Vec::new();
        for raw in &input.occasions {
            match raw.parse::<OccasionTag>() {
                Ok(tag) => {
                    if !occasions.contains(&tag) {
                        occasions.push(tag);
                    }
                }
                Err(_) => push(&mut errors, "occasions", "invalid_occasion"),
            }
        }

        if !errors.is_empty() {
            return Err(errors);
        }
        Ok(Self {
            name,
            gift_type,
            price_min_vnd: input.price_min_vnd,
            price_max_vnd: input.price_max_vnd,
            tags,
            occasions,
        })
    }
}

impl GiftIdeaFields {
    /// The stored search form of the idea: its name as a [`search_key`], so
    /// the admin search finds `Nến thơm` with `nen thom` (P39, plan 4 Task 3).
    pub fn search_text(&self) -> String {
        search_key(&self.name)
    }
}

/// The accent-insensitive form used by the gift idea search, for stored
/// names and queries alike: normalised like a sentence (NFC, lower case,
/// punctuation and extra spaces removed), then without accents (`đ` → `d`).
/// The same text_analysis helpers as `places::domain::search_key`, so `%`
/// and `_` never survive into a query.
///
/// `gift_ideas.search_text` stores this value when an idea is written, so a
/// change to this function (or to `normalize` / `strip_accents`) needs a
/// backfill of existing rows, or old ideas stop matching searches.
pub fn search_key(text: &str) -> String {
    strip_accents(&normalize(text))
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
    use crate::modules::gifts::domain::Holiday;

    fn valid_input() -> GiftIdeaInput {
        GiftIdeaInput {
            name: "  Hộp nến   thơm handmade ".to_owned(),
            gift_type: Some(" Nến thơm ".to_owned()),
            price_min_vnd: 200_000,
            price_max_vnd: 400_000,
            tags: vec![
                "Thư giãn".to_owned(),
                "thư   giãn".to_owned(),
                "Handmade".to_owned(),
            ],
            occasions: vec![
                "valentine".to_owned(),
                "birthday".to_owned(),
                "valentine".to_owned(),
            ],
        }
    }

    fn codes<'a>(errors: &'a FieldErrors, field: &str) -> Vec<&'a str> {
        errors
            .get(field)
            .map(|c| c.iter().map(String::as_str).collect())
            .unwrap_or_default()
    }

    fn errors_of(input: &GiftIdeaInput) -> FieldErrors {
        GiftIdeaFields::validate(input).expect_err("input should be rejected")
    }

    #[test]
    fn accepts_valid_input_and_normalises() {
        let fields = GiftIdeaFields::validate(&valid_input()).expect("valid idea");
        assert_eq!(fields.name, "Hộp nến thơm handmade");
        assert_eq!(fields.gift_type.as_deref(), Some("Nến thơm"));
        assert_eq!(fields.price_min_vnd, 200_000);
        assert_eq!(fields.price_max_vnd, 400_000);
        assert_eq!(fields.tags, ["thư giãn", "handmade"]);
        assert_eq!(
            fields.occasions,
            [
                OccasionTag::Holiday(Holiday::Valentine),
                OccasionTag::Birthday
            ]
        );
    }

    #[test]
    fn empty_tags_and_occasions_are_allowed() {
        let mut input = valid_input();
        input.tags.clear();
        input.occasions.clear();
        let fields = GiftIdeaFields::validate(&input).expect("valid idea");
        assert!(fields.tags.is_empty());
        assert!(fields.occasions.is_empty());
    }

    #[test]
    fn blank_name_is_required() {
        for name in ["", "   ", "\u{200B}"] {
            let mut input = valid_input();
            input.name = name.to_owned();
            assert_eq!(codes(&errors_of(&input), "name"), ["required"], "{name:?}");
        }
    }

    #[test]
    fn name_with_a_control_character_is_invalid() {
        for name in ["Nến\u{0}thơm", "Nến\u{7}thơm"] {
            let input = GiftIdeaInput {
                name: name.to_owned(),
                ..valid_input()
            };
            assert_eq!(codes(&errors_of(&input), "name"), ["invalid"], "{name:?}");
        }
    }

    #[test]
    fn name_longer_than_60_is_too_long() {
        let mut input = valid_input();
        input.name = "ố".repeat(MAX_NAME_CHARS);
        assert_eq!(
            GiftIdeaFields::validate(&input).expect("60 chars").name,
            "ố".repeat(60)
        );
        input.name = "ố".repeat(MAX_NAME_CHARS + 1);
        assert_eq!(codes(&errors_of(&input), "name"), ["too_long"]);
    }

    #[test]
    fn blank_gift_type_is_none() {
        for gift_type in [None, Some(""), Some("   ")] {
            let mut input = valid_input();
            input.gift_type = gift_type.map(str::to_owned);
            let fields = GiftIdeaFields::validate(&input).expect("valid idea");
            assert_eq!(fields.gift_type, None, "{gift_type:?}");
        }
    }

    #[test]
    fn gift_type_is_nfc_limited_and_rejects_control_characters() {
        let mut input = valid_input();
        // "ế" as e + combining circumflex + combining acute.
        input.gift_type = Some("Ne\u{0302}\u{0301}n thơm".to_owned());
        assert_eq!(
            GiftIdeaFields::validate(&input)
                .expect("valid idea")
                .gift_type
                .as_deref(),
            Some("Nến thơm")
        );

        // 60 characters once composed (180 code points before NFC).
        input.gift_type = Some("e\u{0302}\u{0301}".repeat(MAX_GIFT_TYPE_CHARS));
        assert_eq!(
            GiftIdeaFields::validate(&input)
                .expect("60 chars")
                .gift_type
                .map(|t| t.chars().count()),
            Some(60)
        );
        input.gift_type = Some("a".repeat(MAX_GIFT_TYPE_CHARS + 1));
        assert_eq!(codes(&errors_of(&input), "gift_type"), ["too_long"]);

        for gift_type in ["Nến\nthơm", "Nến\tthơm", "Nến\u{0007}thơm"] {
            input.gift_type = Some(gift_type.to_owned());
            assert_eq!(
                codes(&errors_of(&input), "gift_type"),
                ["invalid"],
                "{gift_type:?}"
            );
        }
    }

    #[test]
    fn prices_out_of_range_are_rejected_per_field() {
        let mut input = valid_input();
        input.price_min_vnd = 0;
        input.price_max_vnd = MAX_PRICE_VND;
        assert!(GiftIdeaFields::validate(&input).is_ok());

        input.price_min_vnd = -1;
        input.price_max_vnd = MAX_PRICE_VND + 1;
        let errors = errors_of(&input);
        assert_eq!(codes(&errors, "price_min_vnd"), ["out_of_range"]);
        assert_eq!(codes(&errors, "price_max_vnd"), ["out_of_range"]);
    }

    #[test]
    fn price_min_above_max_rejected() {
        let mut input = valid_input();
        input.price_min_vnd = 400_000;
        input.price_max_vnd = 200_000;
        let errors = errors_of(&input);
        assert_eq!(codes(&errors, "price_max_vnd"), ["min_above_max"]);
        assert!(codes(&errors, "price_min_vnd").is_empty());

        input.price_max_vnd = 400_000;
        assert!(
            GiftIdeaFields::validate(&input).is_ok(),
            "min = max is fine"
        );
    }

    #[test]
    fn more_than_ten_tags_rejected() {
        let words = [
            "một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín", "mười", "mươi",
        ];
        let mut input = valid_input();
        input.tags = words[..MAX_TAGS].iter().map(|w| (*w).to_owned()).collect();
        assert_eq!(
            GiftIdeaFields::validate(&input)
                .expect("10 tags")
                .tags
                .len(),
            10
        );
        input.tags = words.iter().map(|w| (*w).to_owned()).collect();
        assert_eq!(codes(&errors_of(&input), "tags"), ["too_many_tags"]);
    }

    #[test]
    fn tag_that_is_not_a_phrase_is_invalid() {
        for tag in ["", "  ", "quà 2026", "một hai ba bốn năm"] {
            let mut input = valid_input();
            input.tags = vec!["thư giãn".to_owned(), tag.to_owned()];
            assert_eq!(
                codes(&errors_of(&input), "tags"),
                ["invalid_tag"],
                "{tag:?}"
            );
        }
    }

    #[test]
    fn unknown_occasion_code_rejected() {
        for code in ["halloween", "Valentine", "plan", "casual", ""] {
            let mut input = valid_input();
            input.occasions = vec!["valentine".to_owned(), code.to_owned()];
            assert_eq!(
                codes(&errors_of(&input), "occasions"),
                ["invalid_occasion"],
                "{code:?}"
            );
        }
        let mut input = valid_input();
        input.occasions = OccasionTag::ALL.iter().map(|t| t.to_string()).collect();
        assert_eq!(
            GiftIdeaFields::validate(&input)
                .expect("all nine")
                .occasions,
            OccasionTag::ALL
        );
    }

    #[test]
    fn reports_every_failing_field() {
        let input = GiftIdeaInput {
            name: " ".to_owned(),
            gift_type: Some("a".repeat(61)),
            price_min_vnd: -5,
            price_max_vnd: 10,
            tags: vec!["123".to_owned()],
            occasions: vec!["easter".to_owned()],
        };
        let errors = errors_of(&input);
        assert_eq!(codes(&errors, "name"), ["required"]);
        assert_eq!(codes(&errors, "gift_type"), ["too_long"]);
        assert_eq!(codes(&errors, "price_min_vnd"), ["out_of_range"]);
        assert_eq!(codes(&errors, "tags"), ["invalid_tag"]);
        assert_eq!(codes(&errors, "occasions"), ["invalid_occasion"]);
    }

    #[test]
    fn search_text_is_the_name_without_accents_case_or_punctuation() {
        let fields = GiftIdeaFields::validate(&valid_input()).expect("valid idea");
        assert_eq!(fields.search_text(), "hop nen thom handmade");
        let mut input = valid_input();
        input.name = "Đồng hồ GỖ, 100%_bền!".to_owned();
        let fields = GiftIdeaFields::validate(&input).expect("valid idea");
        assert_eq!(fields.search_text(), "dong ho go 100 ben");
        assert_eq!(search_key("  NẾN   thơm "), "nen thom");
        assert_eq!(search_key("%_"), "");
    }
}
