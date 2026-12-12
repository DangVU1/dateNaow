use std::fmt;

use chrono::NaiveTime;

use crate::modules::places::domain::value_objects::geo::{MIN_LAT, MIN_LNG};
use crate::modules::places::domain::{
    Category, DayRange, MAX_PRICE_VND, MIN_RATING_X10, PlaceFields, PlaceInput,
};
use crate::shared::actor::Actor;
use crate::shared::error::FieldErrors;

/// One opening range as the admin typed it: `weekday` 0 (Monday) to 6
/// (Sunday), times as `HH:MM`.
#[derive(Clone, PartialEq, Eq)]
pub struct HoursDraft {
    pub weekday: i64,
    pub opens_at: String,
    pub closes_at: String,
}

/// A place as the admin typed it, for create and for update (which replaces
/// every field). Field names follow the API: `district` is the domain
/// `area`, `rating` is in stars (4.3) and `opening_hours` are the domain
/// `hours`. A missing number is `None`.
#[derive(Clone, PartialEq)]
pub struct PlaceDraft {
    pub name: String,
    pub address: String,
    pub district: String,
    pub lat: Option<f64>,
    pub lng: Option<f64>,
    pub price_min_vnd: Option<i64>,
    pub price_max_vnd: Option<i64>,
    pub rating: Option<f64>,
    pub category: String,
    pub tags: Vec<String>,
    /// Empty means unknown hours.
    pub opening_hours: Vec<HoursDraft>,
}

impl PlaceDraft {
    /// Checks the draft and reports every failing field under its API name:
    ///
    /// - a missing number, or a blank `category`: `required`;
    /// - `category` outside the five categories: `invalid_choice`;
    /// - `rating` outside 1.0-5.0 or not on a 0.1 step (4.25): `out_of_range`;
    /// - an opening range with a weekday outside 0-6 or a time that is not
    ///   exactly `HH:MM` (00:00-23:59): `opening_hours` `invalid_hours`;
    /// - every other rule as in [`PlaceFields::validate`], with `area`,
    ///   `rating_x10` and `hours` reported as `district`, `rating` and
    ///   `opening_hours`.
    pub fn validate(&self) -> Result<PlaceFields, FieldErrors> {
        let mut errors = FieldErrors::new();

        // A missing or unreadable value gets its own code and a valid
        // placeholder, so the domain check does not report it a second time.
        let mut number = |field: &str, value: Option<f64>, placeholder: f64| {
            value.unwrap_or_else(|| {
                push(&mut errors, field, "required");
                placeholder
            })
        };
        let lat = number("lat", self.lat, MIN_LAT);
        let lng = number("lng", self.lng, MIN_LNG);
        let price_min_vnd = self.price_min_vnd.unwrap_or_else(|| {
            push(&mut errors, "price_min_vnd", "required");
            0
        });
        let price_max_vnd = self.price_max_vnd.unwrap_or_else(|| {
            push(&mut errors, "price_max_vnd", "required");
            MAX_PRICE_VND
        });
        let rating_x10 = match self.rating {
            None => {
                push(&mut errors, "rating", "required");
                MIN_RATING_X10
            }
            Some(rating) => rating_x10(rating).unwrap_or_else(|| {
                push(&mut errors, "rating", "out_of_range");
                MIN_RATING_X10
            }),
        };
        let category = self.category.trim();
        let category = if category.is_empty() {
            push(&mut errors, "category", "required");
            Category::Other
        } else {
            category.parse::<Category>().unwrap_or_else(|_| {
                push(&mut errors, "category", "invalid_choice");
                Category::Other
            })
        };
        let hours = match self
            .opening_hours
            .iter()
            .map(HoursDraft::to_range)
            .collect::<Option<Vec<_>>>()
        {
            Some(hours) => hours,
            None => {
                push(&mut errors, "opening_hours", "invalid_hours");
                Vec::new()
            }
        };

        let input = PlaceInput {
            name: self.name.clone(),
            address: self.address.clone(),
            area: self.district.clone(),
            lat,
            lng,
            price_min_vnd,
            price_max_vnd,
            rating_x10,
            category,
            tags: self.tags.clone(),
            hours,
        };
        let domain = PlaceFields::validate(&input);
        let fields = match domain {
            Ok(fields) => Some(fields),
            Err(domain_errors) => {
                for (field, codes) in domain_errors {
                    let field = api_field(&field);
                    // A field already reported above keeps that code only.
                    if errors.contains_key(field) {
                        continue;
                    }
                    for code in codes {
                        push(&mut errors, field, &code);
                    }
                }
                None
            }
        };
        match fields {
            Some(fields) if errors.is_empty() => Ok(fields),
            _ => Err(errors),
        }
    }
}

impl HoursDraft {
    fn to_range(&self) -> Option<DayRange> {
        Some(DayRange {
            weekday: u8::try_from(self.weekday).ok().filter(|day| *day <= 6)?,
            opens_at: parse_hh_mm(&self.opens_at)?,
            closes_at: parse_hh_mm(&self.closes_at)?,
        })
    }
}

/// Written by hand: only the category is printed, never the texts or the
/// coordinates.
impl fmt::Debug for PlaceDraft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlaceDraft")
            .field("category", &self.category)
            .finish_non_exhaustive()
    }
}

/// Rating in stars to the stored ×10 integer (4.3 → 43). `None` for a value
/// that is not finite, not on a 0.1 step or far outside any rating; the
/// 1.0-5.0 range itself is checked by the domain.
fn rating_x10(rating: f64) -> Option<i16> {
    let scaled = rating * 10.0;
    let rounded = scaled.round();
    let on_step = (scaled - rounded).abs() < 1e-6;
    let fits = (f64::from(i16::MIN)..=f64::from(i16::MAX)).contains(&rounded);
    // `rounded` is a whole number inside the i16 range here, so the cast is exact.
    (rounded.is_finite() && on_step && fits).then_some(rounded as i16)
}

/// Exactly `HH:MM`, 00:00 to 23:59. No seconds, no single-digit hour.
fn parse_hh_mm(raw: &str) -> Option<NaiveTime> {
    let bytes = raw.as_bytes();
    if bytes.len() != 5 || bytes[2] != b':' {
        return None;
    }
    let two_digits = |pair: &[u8]| -> Option<u32> {
        match pair {
            [a, b] if a.is_ascii_digit() && b.is_ascii_digit() => {
                Some(u32::from(a - b'0') * 10 + u32::from(b - b'0'))
            }
            _ => None,
        }
    };
    NaiveTime::from_hms_opt(two_digits(&bytes[0..2])?, two_digits(&bytes[3..5])?, 0)
}

/// The API name of a domain field.
fn api_field(domain: &str) -> &str {
    match domain {
        "area" => "district",
        "rating_x10" => "rating",
        "hours" => "opening_hours",
        other => other,
    }
}

fn push(errors: &mut FieldErrors, field: &str, code: &str) {
    let codes = errors.entry(field.to_owned()).or_default();
    if !codes.iter().any(|c| c == code) {
        codes.push(code.to_owned());
    }
}

#[derive(Debug, Clone)]
pub struct CreatePlaceCommand {
    pub actor: Actor,
    pub input: PlaceDraft,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A valid draft: a café open Saturday 18:00 until Sunday 02:00.
    pub(crate) fn draft(name: &str) -> PlaceDraft {
        PlaceDraft {
            name: name.to_owned(),
            address: "12 Lê Lợi".to_owned(),
            district: "Quận 1".to_owned(),
            lat: Some(10.7725),
            lng: Some(106.698),
            price_min_vnd: Some(50_000),
            price_max_vnd: Some(120_000),
            rating: Some(4.3),
            category: "cafe".to_owned(),
            tags: vec!["lãng mạn".to_owned()],
            opening_hours: vec![HoursDraft {
                weekday: 5,
                opens_at: "18:00".to_owned(),
                closes_at: "02:00".to_owned(),
            }],
        }
    }

    fn errors_of(draft: &PlaceDraft) -> FieldErrors {
        draft.validate().expect_err("draft should be rejected")
    }

    #[test]
    fn valid_draft_becomes_place_fields() {
        let fields = draft("Cà phê Mây").validate().expect("valid");
        assert_eq!(fields.area, "Quận 1");
        assert_eq!(fields.rating_x10, 43);
        assert_eq!(fields.category, Category::Cafe);
        assert_eq!(fields.hours.ranges.len(), 1);
        assert_eq!(
            fields.hours.ranges[0].closes_at,
            NaiveTime::from_hms_opt(2, 0, 0).expect("time")
        );
    }

    #[test]
    fn rating_must_be_on_a_tenth_step_inside_one_to_five() {
        for (rating, x10) in [(1.0, 10), (4.3, 43), (4.7, 47), (5.0, 50), (2.9, 29)] {
            let mut d = draft("A");
            d.rating = Some(rating);
            assert_eq!(d.validate().expect("valid").rating_x10, x10, "{rating}");
        }
        for rating in [4.25, 0.9, 5.1, 4.31, -1.0, f64::NAN, f64::INFINITY, 1e300] {
            let mut d = draft("A");
            d.rating = Some(rating);
            assert_eq!(errors_of(&d)["rating"], ["out_of_range"], "{rating}");
        }
    }

    #[test]
    fn hours_must_be_exactly_hh_mm_with_weekday_0_to_6() {
        assert_eq!(parse_hh_mm("07:05"), NaiveTime::from_hms_opt(7, 5, 0));
        assert_eq!(parse_hh_mm("23:59"), NaiveTime::from_hms_opt(23, 59, 0));
        assert_eq!(parse_hh_mm("00:00"), NaiveTime::from_hms_opt(0, 0, 0));
        for bad in [
            "7:00",
            "07:00:00",
            "24:00",
            "12:60",
            "12-00",
            "",
            "ab:cd",
            "+1:00",
            "١٢:٠٠",
        ] {
            assert_eq!(parse_hh_mm(bad), None, "{bad}");
        }

        for (weekday, opens) in [(7, "09:00"), (-1, "09:00"), (0, "9:00")] {
            let mut d = draft("A");
            d.opening_hours = vec![HoursDraft {
                weekday,
                opens_at: opens.to_owned(),
                closes_at: "10:00".to_owned(),
            }];
            assert_eq!(
                errors_of(&d)["opening_hours"],
                ["invalid_hours"],
                "{weekday} {opens}"
            );
        }
    }

    #[test]
    fn domain_errors_use_api_field_names() {
        let mut d = draft("A");
        d.district = String::new();
        d.opening_hours = vec![
            HoursDraft {
                weekday: 0,
                opens_at: "08:00".to_owned(),
                closes_at: "12:00".to_owned(),
            },
            HoursDraft {
                weekday: 0,
                opens_at: "11:00".to_owned(),
                closes_at: "13:00".to_owned(),
            },
        ];
        let errors = errors_of(&d);
        assert_eq!(errors["district"], ["required"]);
        assert_eq!(errors["opening_hours"], ["overlapping_hours"]);
        for domain_name in ["area", "hours", "rating_x10"] {
            assert!(!errors.contains_key(domain_name), "{errors:?}");
        }
    }

    #[test]
    fn missing_values_are_required_and_reported_once() {
        let d = PlaceDraft {
            name: String::new(),
            address: String::new(),
            district: String::new(),
            lat: None,
            lng: None,
            price_min_vnd: None,
            price_max_vnd: None,
            rating: None,
            category: " ".to_owned(),
            tags: Vec::new(),
            opening_hours: Vec::new(),
        };
        let errors = errors_of(&d);
        for field in [
            "name",
            "address",
            "district",
            "lat",
            "lng",
            "price_min_vnd",
            "price_max_vnd",
            "rating",
            "category",
        ] {
            assert_eq!(errors[field], ["required"], "{field}: {errors:?}");
        }
        assert_eq!(errors.len(), 9, "{errors:?}");

        // A given minimum with a missing maximum is not `min_above_max`.
        let mut d = draft("A");
        d.price_min_vnd = Some(MAX_PRICE_VND);
        d.price_max_vnd = None;
        let errors = errors_of(&d);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors["price_max_vnd"], ["required"]);
    }

    #[test]
    fn unknown_category_is_invalid_choice() {
        let mut d = draft("A");
        d.category = "Cafe".to_owned();
        assert_eq!(errors_of(&d)["category"], ["invalid_choice"]);
        d.category = " bar ".to_owned();
        assert_eq!(d.validate().expect("trimmed").category, Category::Bar);
    }

    #[test]
    fn debug_hides_texts_and_coordinates() {
        let printed = format!("{:?}", draft("Quán Bí Mật"));
        assert!(!printed.contains("Bí Mật"), "{printed}");
        assert!(!printed.contains("10.77"), "{printed}");
        assert!(!printed.contains("Lê Lợi"), "{printed}");
    }
}
