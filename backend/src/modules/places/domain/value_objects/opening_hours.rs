//! Weekly opening hours of a place (P34, P39).
//!
//! A range belongs to the weekday it opens on (0 = Monday ... 6 = Sunday).
//! `closes_at <= opens_at` means the place closes after midnight, on the
//! next day (Sunday spills into Monday). `opens_at == closes_at` is invalid:
//! "open all day" is written 00:00-23:59. Ranges are half-open: a place is
//! open at its opening minute and closed at its closing minute. No rows at
//! all means the hours are unknown.

use chrono::{Datelike, NaiveDateTime, NaiveTime, Timelike};

/// Most ranges on one weekday (e.g. a lunch break splits the day in two).
pub const MAX_RANGES_PER_DAY: usize = 2;

const SECONDS_PER_DAY: i64 = 24 * 60 * 60;
const SECONDS_PER_WEEK: i64 = 7 * SECONDS_PER_DAY;

/// One opening range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DayRange {
    /// 0 = Monday ... 6 = Sunday.
    pub weekday: u8,
    pub opens_at: NaiveTime,
    pub closes_at: NaiveTime,
}

/// Validated opening hours, sorted by weekday then opening time.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OpeningHours {
    pub ranges: Vec<DayRange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HoursError {
    /// Weekday above 6, opening equal to closing, or more than two ranges
    /// on one weekday.
    #[error("invalid opening hours")]
    Invalid,
    /// Two ranges share some time, including an overnight spill.
    #[error("opening hours overlap")]
    Overlapping,
}

impl HoursError {
    /// The field error code sent to clients.
    pub fn code(self) -> &'static str {
        match self {
            Self::Invalid => "invalid_hours",
            Self::Overlapping => "overlapping_hours",
        }
    }
}

impl DayRange {
    /// Start of the range in seconds from Monday 00:00.
    fn start_of_week_secs(&self) -> i64 {
        i64::from(self.weekday) * SECONDS_PER_DAY + secs_of_day(self.opens_at)
    }

    /// Length of the range in seconds (overnight ranges run past midnight).
    fn len_secs(&self) -> i64 {
        let (opens, closes) = (secs_of_day(self.opens_at), secs_of_day(self.closes_at));
        if closes > opens {
            closes - opens
        } else {
            SECONDS_PER_DAY - opens + closes
        }
    }

    /// Whether `t` (seconds from Monday 00:00) falls inside the range,
    /// wrapping from Sunday into Monday.
    fn contains_week_secs(&self, t: i64) -> bool {
        (t - self.start_of_week_secs()).rem_euclid(SECONDS_PER_WEEK) < self.len_secs()
    }

    /// Whether the two ranges share any time.
    fn overlaps(&self, other: &DayRange) -> bool {
        self.contains_week_secs(other.start_of_week_secs())
            || other.contains_week_secs(self.start_of_week_secs())
    }
}

impl OpeningHours {
    /// Checks every range and the overlaps between them.
    pub fn new(mut ranges: Vec<DayRange>) -> Result<Self, HoursError> {
        if ranges
            .iter()
            // Compared in whole seconds, as `len_secs` measures ranges.
            .any(|r| r.weekday > 6 || secs_of_day(r.opens_at) == secs_of_day(r.closes_at))
        {
            return Err(HoursError::Invalid);
        }
        for weekday in 0..=6 {
            if ranges.iter().filter(|r| r.weekday == weekday).count() > MAX_RANGES_PER_DAY {
                return Err(HoursError::Invalid);
            }
        }
        // At most 14 ranges by now, so comparing every pair is cheap.
        for (i, a) in ranges.iter().enumerate() {
            if ranges[i + 1..].iter().any(|b| a.overlaps(b)) {
                return Err(HoursError::Overlapping);
            }
        }
        ranges.sort_unstable();
        Ok(Self { ranges })
    }

    /// `None` when no hours are known, otherwise whether the place is open at
    /// `local` (Vietnam time).
    pub fn is_open_at(&self, local: NaiveDateTime) -> Option<bool> {
        if self.ranges.is_empty() {
            return None;
        }
        let t = i64::from(local.weekday().num_days_from_monday()) * SECONDS_PER_DAY
            + secs_of_day(local.time());
        Some(self.ranges.iter().any(|r| r.contains_week_secs(t)))
    }
}

/// Whole seconds since midnight (sub-second parts are ignored).
fn secs_of_day(time: NaiveTime) -> i64 {
    i64::from(time.num_seconds_from_midnight())
}

#[cfg(test)]
mod tests {
    use chrono::NaiveDate;

    use super::*;

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).expect("valid time")
    }

    fn range(weekday: u8, opens: (u32, u32), closes: (u32, u32)) -> DayRange {
        DayRange {
            weekday,
            opens_at: t(opens.0, opens.1),
            closes_at: t(closes.0, closes.1),
        }
    }

    /// 2026-12-07 is a Monday; `day` 0..=6 walks to Sunday 2026-12-13.
    fn at(day: u32, h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 7 + day)
            .expect("valid date")
            .and_time(t(h, m))
    }

    fn hours(ranges: Vec<DayRange>) -> OpeningHours {
        OpeningHours::new(ranges).expect("valid hours")
    }

    #[test]
    fn open_inside_daytime_range() {
        let h = hours(vec![range(0, (8, 0), (22, 0))]);
        assert_eq!(h.is_open_at(at(0, 8, 0)), Some(true));
        assert_eq!(h.is_open_at(at(0, 12, 30)), Some(true));
        assert_eq!(h.is_open_at(at(0, 21, 59)), Some(true));
        // Only Monday is listed: Tuesday at noon is closed.
        assert_eq!(h.is_open_at(at(1, 12, 30)), Some(false));
    }

    #[test]
    fn closed_before_opening_and_at_closing_time() {
        let h = hours(vec![range(0, (8, 0), (22, 0))]);
        assert_eq!(h.is_open_at(at(0, 7, 59)), Some(false));
        assert_eq!(h.is_open_at(at(0, 22, 0)), Some(false));
    }

    #[test]
    fn overnight_range_is_open_after_midnight_on_next_day() {
        // Saturday 18:00-02:00.
        let h = hours(vec![range(5, (18, 0), (2, 0))]);
        assert_eq!(h.is_open_at(at(5, 23, 0)), Some(true));
        assert_eq!(h.is_open_at(at(6, 1, 30)), Some(true));
        assert_eq!(h.is_open_at(at(6, 2, 0)), Some(false));
        // Saturday early morning is not covered by Saturday's evening range.
        assert_eq!(h.is_open_at(at(5, 1, 30)), Some(false));
    }

    #[test]
    fn sunday_overnight_range_wraps_to_monday() {
        let h = hours(vec![range(6, (20, 0), (3, 0))]);
        assert_eq!(h.is_open_at(at(0, 2, 59)), Some(true));
        assert_eq!(h.is_open_at(at(0, 3, 0)), Some(false));
    }

    #[test]
    fn all_day_range_and_lunch_break() {
        let h = hours(vec![
            range(2, (0, 0), (23, 59)),
            range(3, (7, 0), (11, 0)),
            range(3, (13, 0), (21, 0)),
        ]);
        assert_eq!(h.is_open_at(at(2, 0, 0)), Some(true));
        assert_eq!(h.is_open_at(at(2, 23, 58)), Some(true));
        assert_eq!(h.is_open_at(at(3, 12, 0)), Some(false));
        assert_eq!(h.is_open_at(at(3, 13, 0)), Some(true));
    }

    #[test]
    fn no_rows_means_unknown() {
        let h = hours(Vec::new());
        assert_eq!(h.is_open_at(at(0, 12, 0)), None);
        assert_eq!(OpeningHours::default().is_open_at(at(3, 3, 0)), None);
    }

    #[test]
    fn rejects_equal_open_and_close_and_overlaps() {
        assert_eq!(
            OpeningHours::new(vec![range(0, (9, 0), (9, 0))]),
            Err(HoursError::Invalid)
        );
        // Equal to the second: a fraction of a second must not turn the
        // range into a 24-hour one.
        let half_past = NaiveTime::from_hms_milli_opt(9, 0, 0, 500).expect("time");
        assert_eq!(
            OpeningHours::new(vec![DayRange {
                weekday: 0,
                opens_at: half_past,
                closes_at: NaiveTime::from_hms_opt(9, 0, 0).expect("time"),
            }]),
            Err(HoursError::Invalid)
        );
        // Weekday 7 does not exist.
        assert_eq!(
            OpeningHours::new(vec![range(7, (9, 0), (17, 0))]),
            Err(HoursError::Invalid)
        );
        // At most two ranges per weekday.
        assert_eq!(
            OpeningHours::new(vec![
                range(1, (6, 0), (8, 0)),
                range(1, (10, 0), (12, 0)),
                range(1, (14, 0), (16, 0)),
            ]),
            Err(HoursError::Invalid)
        );
        // Same day.
        assert_eq!(
            OpeningHours::new(vec![range(1, (8, 0), (12, 0)), range(1, (11, 0), (14, 0))]),
            Err(HoursError::Overlapping)
        );
        // Friday's overnight range spills into Saturday morning.
        assert_eq!(
            OpeningHours::new(vec![range(4, (18, 0), (3, 0)), range(5, (2, 0), (10, 0))]),
            Err(HoursError::Overlapping)
        );
        // Sunday's overnight range spills into Monday morning.
        assert_eq!(
            OpeningHours::new(vec![range(6, (20, 0), (2, 0)), range(0, (1, 0), (9, 0))]),
            Err(HoursError::Overlapping)
        );
        // Touching ranges do not overlap (ranges are half-open).
        assert!(
            OpeningHours::new(vec![range(4, (18, 0), (3, 0)), range(5, (3, 0), (10, 0))]).is_ok()
        );
        assert!(
            OpeningHours::new(vec![range(1, (7, 0), (11, 0)), range(1, (11, 0), (14, 0))]).is_ok()
        );
    }

    #[test]
    fn ranges_are_sorted() {
        let h = hours(vec![
            range(3, (13, 0), (21, 0)),
            range(0, (8, 0), (9, 0)),
            range(3, (7, 0), (11, 0)),
        ]);
        let order: Vec<_> = h.ranges.iter().map(|r| (r.weekday, r.opens_at)).collect();
        assert_eq!(order, [(0, t(8, 0)), (3, t(7, 0)), (3, t(13, 0))]);
    }

    #[test]
    fn error_codes_match_api_contract() {
        assert_eq!(HoursError::Invalid.code(), "invalid_hours");
        assert_eq!(HoursError::Overlapping.code(), "overlapping_hours");
    }
}
