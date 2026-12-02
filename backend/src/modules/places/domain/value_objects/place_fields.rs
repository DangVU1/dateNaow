//! The admin-editable fields of a place and their rules (P39).
//!
//! Name 1-100, address 1-200 and area 1-50 characters (one line, cleaned
//! like other user text). Coordinates inside the Saigon box. Price per
//! person 0-100 000 000 VND with min ≤ max. Rating 1.0-5.0 in steps of 0.1,
//! stored ×10 (43 = 4.3★). At most 10 tags, each a dictionary
//! [`Phrase`], stored normalised and without duplicates. Opening hours as in
//! [`OpeningHours`].

use crate::modules::places::domain::FieldErrors;
use crate::modules::places::domain::enums::category::Category;
use crate::modules::places::domain::value_objects::geo::{GeoPoint, valid_lat, valid_lng};
use crate::modules::places::domain::value_objects::opening_hours::{DayRange, OpeningHours};
use crate::modules::text_analysis::domain::Phrase;
use crate::modules::text_analysis::domain::services::normalize::{normalize, strip_accents};
use crate::shared::text::clean_user_line;

pub const MAX_NAME_CHARS: usize = 100;
pub const MAX_ADDRESS_CHARS: usize = 200;
pub const MAX_AREA_CHARS: usize = 50;
/// Highest price per person, in VND.
pub const MAX_PRICE_VND: i64 = 100_000_000;
/// 1.0★ and 5.0★, stored ×10.
pub const MIN_RATING_X10: i16 = 10;
pub const MAX_RATING_X10: i16 = 50;
/// Most tags on one place.
pub const MAX_TAGS: usize = 10;

/// Raw place fields as received from the admin, before validation.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceInput {
    pub name: String,
    pub address: String,
    /// District: one of the appendix A names or any other 1-50 characters.
    pub area: String,
    pub lat: f64,
    pub lng: f64,
    pub price_min_vnd: i64,
    pub price_max_vnd: i64,
    /// Rating ×10 (4.3★ → 43).
    pub rating_x10: i16,
    pub category: Category,
    pub tags: Vec<String>,
    /// Empty means unknown hours.
    pub hours: Vec<DayRange>,
}

/// Validated place fields.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceFields {
    pub name: String,
    pub address: String,
    pub area: String,
    pub location: GeoPoint,
    pub price_min_vnd: i64,
    pub price_max_vnd: i64,
    pub rating_x10: i16,
    pub category: Category,
    /// Normalised tags, without duplicates, in the order given.
    pub tags: Vec<String>,
    pub hours: OpeningHours,
}

impl PlaceFields {
    /// Validates every field and reports all failing fields with their codes:
    /// `required`, `too_long`, `out_of_range`, `min_above_max`,
    /// `too_many_tags`, `invalid_tag`, `invalid_hours`, `overlapping_hours`.
    pub fn validate(input: &PlaceInput) -> Result<Self, FieldErrors> {
        let mut errors = FieldErrors::new();

        let name = text_field(&mut errors, "name", &input.name, MAX_NAME_CHARS);
        let address = text_field(&mut errors, "address", &input.address, MAX_ADDRESS_CHARS);
        let area = text_field(&mut errors, "area", &input.area, MAX_AREA_CHARS);

        if !valid_lat(input.lat) {
            push(&mut errors, "lat", "out_of_range");
        }
        if !valid_lng(input.lng) {
            push(&mut errors, "lng", "out_of_range");
        }
        let location = GeoPoint::new(input.lat, input.lng).ok();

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
            push(&mut errors, "price_min_vnd", "min_above_max");
        }

        if !(MIN_RATING_X10..=MAX_RATING_X10).contains(&input.rating_x10) {
            push(&mut errors, "rating_x10", "out_of_range");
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

        let hours = match OpeningHours::new(input.hours.clone()) {
            Ok(hours) => Some(hours),
            Err(e) => {
                push(&mut errors, "hours", e.code());
                None
            }
        };

        match (name, address, area, location, hours) {
            (Some(name), Some(address), Some(area), Some(location), Some(hours))
                if errors.is_empty() =>
            {
                Ok(Self {
                    name,
                    address,
                    area,
                    location,
                    price_min_vnd: input.price_min_vnd,
                    price_max_vnd: input.price_max_vnd,
                    rating_x10: input.rating_x10,
                    category: input.category,
                    tags,
                    hours,
                })
            }
            _ => Err(errors),
        }
    }

    /// The rating in stars (43 → 4.3).
    pub fn rating(&self) -> f64 {
        f64::from(self.rating_x10) / 10.0
    }

    /// What place search matches against: name, address and area, as one
    /// [`search_key`]. Stored with the place on every write.
    pub fn search_text(&self) -> String {
        search_key(&format!("{} {} {}", self.name, self.address, self.area))
    }
}

/// The accent-insensitive form used by place search, for stored texts and
/// queries alike: normalised like a sentence (NFC, lower case, punctuation
/// turned into spaces, single spaces), then without accents (`đ` → `d`).
/// `Phở Hòa` and `pho  hoa!` both give `pho hoa`.
///
/// `places.search_text` stores this value when a place is written, so a
/// change to this function (or to `normalize` / `strip_accents`) needs a
/// backfill of existing rows, or old places stop matching searches.
pub fn search_key(text: &str) -> String {
    strip_accents(&normalize(text))
}

/// Cleans one line of text and checks it is 1..=`max_chars` characters.
fn text_field(
    errors: &mut FieldErrors,
    field: &str,
    raw: &str,
    max_chars: usize,
) -> Option<String> {
    let cleaned = clean_user_line(raw);
    if cleaned.is_empty() {
        push(errors, field, "required");
        None
    } else if cleaned.chars().count() > max_chars {
        push(errors, field, "too_long");
        None
    } else {
        Some(cleaned)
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
    use chrono::NaiveTime;

    use super::*;

    fn valid_input() -> PlaceInput {
        PlaceInput {
            name: "  Cà phê   Mây ".to_owned(),
            address: "12 Lê Lợi, Bến Nghé".to_owned(),
            area: "Quận 1".to_owned(),
            lat: 10.7725,
            lng: 106.6980,
            price_min_vnd: 50_000,
            price_max_vnd: 120_000,
            rating_x10: 43,
            category: Category::Cafe,
            tags: vec!["Lãng mạn".to_owned(), "yên tĩnh".to_owned()],
            hours: vec![DayRange {
                weekday: 0,
                opens_at: NaiveTime::from_hms_opt(7, 0, 0).expect("time"),
                closes_at: NaiveTime::from_hms_opt(22, 0, 0).expect("time"),
            }],
        }
    }

    fn codes<'a>(errors: &'a FieldErrors, field: &str) -> Vec<&'a str> {
        errors
            .get(field)
            .map(|c| c.iter().map(String::as_str).collect())
            .unwrap_or_default()
    }

    fn errors_of(input: &PlaceInput) -> FieldErrors {
        PlaceFields::validate(input).expect_err("input should be rejected")
    }

    #[test]
    fn accepts_valid_input_and_normalises() {
        let fields = PlaceFields::validate(&valid_input()).expect("valid place");
        assert_eq!(fields.name, "Cà phê Mây");
        assert_eq!(fields.tags, ["lãng mạn", "yên tĩnh"]);
        assert_eq!(fields.rating_x10, 43);
        assert!((fields.rating() - 4.3).abs() < 1e-12);
        assert_eq!(fields.hours.ranges.len(), 1);
    }

    #[test]
    fn price_min_above_max_is_rejected() {
        let mut input = valid_input();
        input.price_min_vnd = 300_000;
        input.price_max_vnd = 200_000;
        assert_eq!(
            codes(&errors_of(&input), "price_min_vnd"),
            ["min_above_max"]
        );

        input.price_min_vnd = 200_000;
        assert!(PlaceFields::validate(&input).is_ok(), "min == max is fine");

        input.price_min_vnd = -1;
        assert_eq!(codes(&errors_of(&input), "price_min_vnd"), ["out_of_range"]);
        input.price_min_vnd = 0;
        input.price_max_vnd = MAX_PRICE_VND + 1;
        assert_eq!(codes(&errors_of(&input), "price_max_vnd"), ["out_of_range"]);
        input.price_max_vnd = MAX_PRICE_VND;
        assert!(PlaceFields::validate(&input).is_ok());
    }

    #[test]
    fn rating_outside_1_to_5_is_rejected() {
        for bad in [0, 9, 51, -10] {
            let mut input = valid_input();
            input.rating_x10 = bad;
            assert_eq!(
                codes(&errors_of(&input), "rating_x10"),
                ["out_of_range"],
                "{bad}"
            );
        }
        for good in [MIN_RATING_X10, MAX_RATING_X10] {
            let mut input = valid_input();
            input.rating_x10 = good;
            assert!(PlaceFields::validate(&input).is_ok(), "{good}");
        }
    }

    #[test]
    fn more_than_ten_tags_is_rejected() {
        let words = [
            "một",
            "hai",
            "ba",
            "bốn",
            "năm",
            "sáu",
            "bảy",
            "tám",
            "chín",
            "mười",
            "mười một",
        ];
        let mut input = valid_input();
        input.tags = words.iter().map(|w| (*w).to_owned()).collect();
        assert_eq!(codes(&errors_of(&input), "tags"), ["too_many_tags"]);

        input.tags.truncate(MAX_TAGS);
        assert_eq!(
            PlaceFields::validate(&input).expect("ten tags").tags.len(),
            MAX_TAGS
        );
    }

    #[test]
    fn tags_must_be_phrases_and_are_deduplicated() {
        let mut input = valid_input();
        input.tags = vec!["iphone 15".to_owned(), "   ".to_owned()];
        assert_eq!(codes(&errors_of(&input), "tags"), ["invalid_tag"]);

        input.tags = vec!["Lãng Mạn".to_owned(), "lãng mạn!".to_owned()];
        assert_eq!(
            PlaceFields::validate(&input).expect("valid").tags,
            ["lãng mạn"]
        );
    }

    #[test]
    fn text_fields_are_required_and_limited_in_characters() {
        let mut input = valid_input();
        input.name = " \n ".to_owned();
        input.address = String::new();
        input.area = "\u{200B}".to_owned();
        let errors = errors_of(&input);
        assert_eq!(codes(&errors, "name"), ["required"]);
        assert_eq!(codes(&errors, "address"), ["required"]);
        assert_eq!(codes(&errors, "area"), ["required"]);

        let mut input = valid_input();
        input.name = "ữ".repeat(MAX_NAME_CHARS);
        input.address = "ữ".repeat(MAX_ADDRESS_CHARS);
        input.area = "ữ".repeat(MAX_AREA_CHARS);
        assert!(
            PlaceFields::validate(&input).is_ok(),
            "limits count characters"
        );

        input.name = "a".repeat(MAX_NAME_CHARS + 1);
        input.address = "a".repeat(MAX_ADDRESS_CHARS + 1);
        input.area = "a".repeat(MAX_AREA_CHARS + 1);
        let errors = errors_of(&input);
        assert_eq!(codes(&errors, "name"), ["too_long"]);
        assert_eq!(codes(&errors, "address"), ["too_long"]);
        assert_eq!(codes(&errors, "area"), ["too_long"]);
    }

    #[test]
    fn coordinates_outside_saigon_are_rejected() {
        let mut input = valid_input();
        input.lat = 21.0285;
        input.lng = f64::NAN;
        let errors = errors_of(&input);
        assert_eq!(codes(&errors, "lat"), ["out_of_range"]);
        assert_eq!(codes(&errors, "lng"), ["out_of_range"]);
    }

    #[test]
    fn bad_hours_are_reported_with_their_code() {
        let nine = NaiveTime::from_hms_opt(9, 0, 0).expect("time");
        let mut input = valid_input();
        input.hours = vec![DayRange {
            weekday: 1,
            opens_at: nine,
            closes_at: nine,
        }];
        assert_eq!(codes(&errors_of(&input), "hours"), ["invalid_hours"]);

        let mut input = valid_input();
        input.hours.push(DayRange {
            weekday: 0,
            opens_at: nine,
            closes_at: NaiveTime::from_hms_opt(23, 0, 0).expect("time"),
        });
        assert_eq!(codes(&errors_of(&input), "hours"), ["overlapping_hours"]);
    }

    #[test]
    fn search_text_joins_name_address_and_area_without_accents() {
        let fields = PlaceFields::validate(&valid_input()).expect("valid place");
        assert_eq!(fields.search_text(), "ca phe may 12 le loi ben nghe quan 1");
        assert_eq!(search_key("  Phở   HÒA!! "), "pho hoa");
        assert_eq!(search_key("Đà Lạt"), "da lat");
        assert_eq!(search_key("100%_\\"), "100");
        assert_eq!(search_key("%_"), "");
    }

    #[test]
    fn collects_every_failing_field() {
        let mut input = valid_input();
        input.name = String::new();
        input.rating_x10 = 60;
        input.price_min_vnd = 10;
        input.price_max_vnd = 5;
        let errors = errors_of(&input);
        let fields: Vec<_> = errors.keys().map(String::as_str).collect();
        assert_eq!(fields, ["name", "price_min_vnd", "rating_x10"]);
    }
}
