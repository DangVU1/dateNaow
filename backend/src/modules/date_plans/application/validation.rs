//! Input checks shared by the date plan use cases. Each adds its error code
//! to `errors` under the request's field name and returns the parsed value
//! when it is valid, so a use case can report every bad field at once.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::modules::date_plans::application::error::{CONTENT_FIELD, INVALID};
use crate::modules::date_plans::domain::{
    Area, Areas, Budget, CustomPlace, ItemContent, Mode, QuickReply, start_is_allowed,
};
use crate::modules::places::domain::GeoPoint;
use crate::modules::places::domain::value_objects::geo::{valid_lat, valid_lng};
use crate::shared::error::FieldErrors;

/// Not one of the allowed values.
pub const INVALID_CHOICE: &str = "invalid_choice";
/// Outside the allowed range.
pub const OUT_OF_RANGE: &str = "out_of_range";
/// A value that is required is missing.
pub const REQUIRED: &str = "required";
/// A value that must not be given here.
pub const NOT_ALLOWED: &str = "not_allowed";
/// A location must be exactly one of `{lat, lng}` and `{area}`; a chat
/// line or a confirmed place exactly one of its shapes.
pub const EXACTLY_ONE: &str = "exactly_one";

pub(crate) fn push(errors: &mut FieldErrors, field: &str, code: &str) {
    errors
        .entry(field.to_owned())
        .or_default()
        .push(code.to_owned());
}

/// `together` or `surprise`.
pub(crate) fn mode(raw: &str, errors: &mut FieldErrors) -> Option<Mode> {
    let mode = raw.parse().ok();
    if mode.is_none() {
        push(errors, "mode", INVALID_CHOICE);
    }
    mode
}

/// Strictly after `now` and at most a year ahead (P31).
pub(crate) fn starts_at(
    at: DateTime<Utc>,
    now: DateTime<Utc>,
    errors: &mut FieldErrors,
) -> Option<DateTime<Utc>> {
    if start_is_allowed(at, now) {
        Some(at)
    } else {
        push(errors, "starts_at", OUT_OF_RANGE);
        None
    }
}

/// 50 000 - 100 000 000 VND (P32).
pub(crate) fn outing(vnd: i64, errors: &mut FieldErrors) -> Option<Budget> {
    let budget = Budget::outing(vnd).ok();
    if budget.is_none() {
        push(errors, "outing_budget_vnd", OUT_OF_RANGE);
    }
    budget
}

/// 0 - 100 000 000 VND (P32), reported under `field`.
pub(crate) fn gift(vnd: i64, field: &str, errors: &mut FieldErrors) -> Option<Budget> {
    let budget = Budget::gift(vnd).ok();
    if budget.is_none() {
        push(errors, field, OUT_OF_RANGE);
    }
    budget
}

/// A name from the fixed list, exactly as listed (plan 3 Appendix A),
/// reported under `field`.
pub(crate) fn area(name: &str, field: &str, errors: &mut FieldErrors) -> Option<Area> {
    let area = Areas::find(name);
    if area.is_none() {
        push(errors, field, INVALID_CHOICE);
    }
    area
}

/// Raw location fields: exactly one of `{lat, lng}` and `{area}`.
pub(crate) enum LocationInput {
    Point(GeoPoint),
    Area(Area),
}

/// Checks a location body (P33): exactly one of the two shapes
/// (`location`: `exactly_one`), both coordinates given (`required`) and
/// inside the Saigon box (`out_of_range`), or a known area
/// (`invalid_choice`).
pub(crate) fn location(
    lat: Option<f64>,
    lng: Option<f64>,
    area_name: Option<&str>,
    errors: &mut FieldErrors,
) -> Option<LocationInput> {
    let has_point = lat.is_some() || lng.is_some();
    match (has_point, area_name) {
        (true, Some(_)) | (false, None) => {
            push(errors, "location", EXACTLY_ONE);
            None
        }
        (false, Some(name)) => area(name, "area", errors).map(LocationInput::Area),
        (true, None) => {
            let lat = coordinate(lat, "lat", valid_lat, errors);
            let lng = coordinate(lng, "lng", valid_lng, errors);
            let (lat, lng) = (lat?, lng?);
            GeoPoint::new(lat, lng).ok().map(LocationInput::Point)
        }
    }
}

/// Raw fields of a chat line or a confirmed place (P35). `quick_code` is
/// `None` where quick replies have no field (confirming a surprise plan).
pub(crate) struct ContentInput<'a> {
    pub place_id: Option<Uuid>,
    pub custom_name: Option<&'a str>,
    pub custom_address: Option<&'a str>,
    pub quick_code: Option<&'a str>,
}

/// Checks a chat line body: exactly one of `place_id`, `custom_name` +
/// `custom_address` and `quick_code` (`content`: `exactly_one`); a custom
/// place cleaned and length-checked (`custom_name`, `custom_address`:
/// `required`, `too_long`); a quick reply from the fixed list
/// (`quick_code`: `invalid`). Whether a catalogue place is visible is
/// checked by the repository (409 `place_unavailable`).
pub(crate) fn content(input: &ContentInput<'_>) -> Result<ItemContent, FieldErrors> {
    let mut errors = FieldErrors::new();
    let custom = input.custom_name.is_some() || input.custom_address.is_some();
    let shapes = [input.place_id.is_some(), custom, input.quick_code.is_some()];
    if shapes.iter().filter(|given| **given).count() != 1 {
        push(&mut errors, CONTENT_FIELD, EXACTLY_ONE);
        return Err(errors);
    }
    if let Some(place_id) = input.place_id {
        return Ok(ItemContent::Place(place_id));
    }
    if let Some(code) = input.quick_code {
        return code
            .parse::<QuickReply>()
            .map(ItemContent::QuickReply)
            .map_err(|_| {
                push(&mut errors, "quick_code", INVALID);
                errors
            });
    }
    CustomPlace::parse(
        input.custom_name.unwrap_or_default(),
        input.custom_address.unwrap_or_default(),
    )
    .map(ItemContent::Custom)
}

fn coordinate(
    value: Option<f64>,
    field: &str,
    valid: fn(f64) -> bool,
    errors: &mut FieldErrors,
) -> Option<f64> {
    match value {
        None => {
            push(errors, field, REQUIRED);
            None
        }
        Some(value) if !valid(value) => {
            push(errors, field, OUT_OF_RANGE);
            None
        }
        Some(value) => Some(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn codes(errors: &FieldErrors, field: &str) -> Vec<String> {
        errors.get(field).cloned().unwrap_or_default()
    }

    #[test]
    fn location_needs_exactly_one_shape() {
        for (lat, lng, area) in [
            (None, None, None),
            (Some(10.77), Some(106.7), Some("Quận 1")),
            (Some(10.77), None, Some("Quận 1")),
        ] {
            let mut errors = FieldErrors::new();
            assert!(location(lat, lng, area, &mut errors).is_none());
            assert_eq!(codes(&errors, "location"), [EXACTLY_ONE]);
        }
    }

    #[test]
    fn location_point_is_checked_per_coordinate() {
        let mut errors = FieldErrors::new();
        assert!(location(Some(10.77), None, None, &mut errors).is_none());
        assert_eq!(codes(&errors, "lng"), [REQUIRED]);
        let mut errors = FieldErrors::new();
        assert!(location(Some(21.0), Some(105.8), None, &mut errors).is_none());
        assert_eq!(codes(&errors, "lat"), [OUT_OF_RANGE]);
        assert_eq!(codes(&errors, "lng"), [OUT_OF_RANGE]);
        let mut errors = FieldErrors::new();
        let point = location(Some(10.77), Some(106.7), None, &mut errors);
        assert!(matches!(point, Some(LocationInput::Point(_))));
        assert!(errors.is_empty());
    }

    fn input<'a>(
        place_id: Option<Uuid>,
        custom: Option<(&'a str, &'a str)>,
        quick_code: Option<&'a str>,
    ) -> ContentInput<'a> {
        ContentInput {
            place_id,
            custom_name: custom.map(|(name, _)| name),
            custom_address: custom.map(|(_, address)| address),
            quick_code,
        }
    }

    #[test]
    fn content_needs_exactly_one_shape() {
        let id = Uuid::from_u128(7);
        for bad in [
            input(None, None, None),
            input(Some(id), Some(("Nhà", "1 A")), None),
            input(Some(id), None, Some("too_far")),
            input(None, Some(("Nhà", "1 A")), Some("too_far")),
            input(Some(id), Some(("Nhà", "1 A")), Some("too_far")),
        ] {
            let errors = content(&bad).expect_err("not one shape");
            assert_eq!(codes(&errors, CONTENT_FIELD), [EXACTLY_ONE]);
            assert_eq!(errors.len(), 1, "{errors:?}");
        }
        assert_eq!(
            content(&input(Some(id), None, None)),
            Ok(ItemContent::Place(id))
        );
        assert_eq!(
            content(&input(None, None, Some("looks_good"))),
            Ok(ItemContent::QuickReply(QuickReply::LooksGood))
        );
        let custom = content(&input(None, Some((" Nhà  bà Tư ", "1 A")), None));
        let Ok(ItemContent::Custom(place)) = custom else {
            panic!("expected a custom place, got {custom:?}");
        };
        assert_eq!(place.name(), "Nhà bà Tư");
    }

    #[test]
    fn content_checks_codes_and_custom_fields() {
        let errors = content(&input(None, None, Some("TOO_FAR"))).expect_err("unknown");
        assert_eq!(codes(&errors, "quick_code"), [INVALID]);
        // One custom field alone is the custom shape, missing the other.
        let half = ContentInput {
            custom_name: Some("Nhà"),
            ..input(None, None, None)
        };
        let errors = content(&half).expect_err("no address");
        assert_eq!(codes(&errors, "custom_address"), [REQUIRED]);
        let long = "a".repeat(101);
        let errors = content(&input(None, Some((&long, " ")), None)).expect_err("bad custom");
        assert_eq!(codes(&errors, "custom_name"), ["too_long"]);
        assert_eq!(codes(&errors, "custom_address"), [REQUIRED]);
    }

    #[test]
    fn location_area_must_be_listed() {
        let mut errors = FieldErrors::new();
        assert!(location(None, None, Some("Quận 2"), &mut errors).is_none());
        assert_eq!(codes(&errors, "area"), [INVALID_CHOICE]);
        let mut errors = FieldErrors::new();
        let area = location(None, None, Some("Thủ Đức"), &mut errors);
        assert!(matches!(area, Some(LocationInput::Area(..))));
    }
}
