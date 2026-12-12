//! Calendar dates in Vietnam time (UTC+07:00, no daylight saving; P28).

use chrono::{DateTime, FixedOffset, NaiveDate, Utc};

/// Vietnam's fixed offset from UTC, e.g. to read a plan's start time as
/// local opening hours are written (plan 3 Task 6).
pub const VN_OFFSET: FixedOffset = match FixedOffset::east_opt(7 * 3600) {
    Some(offset) => offset,
    None => panic!("+07:00 is a valid offset"),
};

/// Today's date in Vietnam at the instant `now`.
pub fn vn_today(now: DateTime<Utc>) -> NaiveDate {
    now.with_timezone(&VN_OFFSET).date_naive()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(rfc3339: &str) -> DateTime<Utc> {
        rfc3339.parse().expect("valid timestamp")
    }

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
    }

    #[test]
    fn vietnam_is_seven_hours_ahead_of_utc() {
        assert_eq!(vn_today(at("2026-11-25T16:59:59Z")), date(2026, 11, 25));
        assert_eq!(vn_today(at("2026-11-25T17:00:00Z")), date(2026, 11, 26));
        assert_eq!(vn_today(at("2026-12-31T17:00:00Z")), date(2027, 1, 1));
    }
}
