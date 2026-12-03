//! Input checks shared by the date plan use cases. Each adds its error code
//! to `errors` under the request's field name and returns the parsed value
//! when it is valid, so a use case can report every bad field at once.

use chrono::{DateTime, Utc};

use crate::modules::date_plans::domain::{Area, Areas, Budget, Mode, start_is_allowed};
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
/// A location must be exactly one of `{lat, lng}` and `{area}`.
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
