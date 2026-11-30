use std::fmt;

use chrono::{Datelike, NaiveDate};

use crate::modules::partner_notes::domain::{FieldErrors, field_error};

/// Earliest accepted birth year (P22).
pub const MIN_BIRTH_YEAR: i16 = 1900;

/// A leap year, to check a day and month without a year (29 February is fine).
const ANY_LEAP_YEAR: i32 = 2000;

/// The partner's birthday as the author wrote it down (P22): day and month
/// are required, the year is optional.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct PartnerBirthday {
    day: i16,
    month: i16,
    year: Option<i16>,
}

impl PartnerBirthday {
    /// Validates a new birthday against `today` (Vietnam time):
    /// - `{"date": ["invalid_date"]}` for a day and month that never exist
    ///   (31 April), or 29 February with a year that is not a leap year;
    /// - `{"year": ["year_out_of_range"]}` for a year before 1900 or after
    ///   the current year, or a full date later than today.
    pub fn new(
        day: i16,
        month: i16,
        year: Option<i16>,
        today: NaiveDate,
    ) -> Result<Self, FieldErrors> {
        calendar_date(ANY_LEAP_YEAR, day, month).ok_or_else(invalid_date)?;
        if let Some(year) = year {
            if year < MIN_BIRTH_YEAR || i32::from(year) > today.year() {
                return Err(year_out_of_range());
            }
            let date = calendar_date(i32::from(year), day, month).ok_or_else(invalid_date)?;
            if date > today {
                return Err(year_out_of_range());
            }
        }
        Ok(Self { day, month, year })
    }

    /// Rebuilds a stored birthday. Only the calendar is checked, since "today"
    /// has moved on since it was saved. `None` for a corrupt row.
    pub fn restore(day: i16, month: i16, year: Option<i16>) -> Option<Self> {
        calendar_date(year.map_or(ANY_LEAP_YEAR, i32::from), day, month)?;
        Some(Self { day, month, year })
    }

    pub fn day(&self) -> i16 {
        self.day
    }

    pub fn month(&self) -> i16 {
        self.month
    }

    pub fn year(&self) -> Option<i16> {
        self.year
    }
}

/// Written by hand so the date is never printed (it is private to the author).
impl fmt::Debug for PartnerBirthday {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PartnerBirthday")
            .field("has_year", &self.year.is_some())
            .finish_non_exhaustive()
    }
}

fn calendar_date(year: i32, day: i16, month: i16) -> Option<NaiveDate> {
    let month = u32::try_from(month).ok()?;
    let day = u32::try_from(day).ok()?;
    NaiveDate::from_ymd_opt(year, month, day)
}

fn invalid_date() -> FieldErrors {
    field_error("date", "invalid_date")
}

fn year_out_of_range() -> FieldErrors {
    field_error("year", "year_out_of_range")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-11-25, the default test clock's date in Vietnam.
    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 25).expect("valid date")
    }

    #[test]
    fn birthday_29_feb_ok_without_year_or_in_leap_year() {
        let no_year = PartnerBirthday::new(29, 2, None, today()).expect("no year");
        assert_eq!(
            (no_year.day(), no_year.month(), no_year.year()),
            (29, 2, None)
        );
        assert!(PartnerBirthday::new(29, 2, Some(2000), today()).is_ok());
        assert!(PartnerBirthday::new(29, 2, Some(2024), today()).is_ok());
        assert_eq!(
            PartnerBirthday::new(29, 2, Some(1999), today()),
            Err(invalid_date())
        );
    }

    #[test]
    fn birthday_31_apr_is_invalid() {
        for (day, month) in [(31, 4), (0, 1), (32, 1), (1, 0), (1, 13), (-1, 5), (30, 2)] {
            assert_eq!(
                PartnerBirthday::new(day, month, None, today()),
                Err(invalid_date()),
                "{day}/{month}"
            );
        }
    }

    #[test]
    fn birthday_future_year_rejected() {
        assert_eq!(
            PartnerBirthday::new(1, 1, Some(2027), today()),
            Err(year_out_of_range())
        );
        assert_eq!(
            PartnerBirthday::new(1, 1, Some(1899), today()),
            Err(year_out_of_range())
        );
        assert!(PartnerBirthday::new(1, 1, Some(MIN_BIRTH_YEAR), today()).is_ok());
    }

    #[test]
    fn birthday_later_this_year_with_current_year_is_rejected() {
        assert_eq!(
            PartnerBirthday::new(26, 11, Some(2026), today()),
            Err(year_out_of_range())
        );
        assert!(PartnerBirthday::new(25, 11, Some(2026), today()).is_ok());
        // Without a year the same day is just a birthday later this year.
        assert!(PartnerBirthday::new(26, 11, None, today()).is_ok());
    }

    #[test]
    fn debug_hides_the_date() {
        let birthday = PartnerBirthday::new(17, 8, Some(1999), today()).expect("valid");
        let debug = format!("{birthday:?}");
        for part in ["17", "8", "1999"] {
            assert!(!debug.contains(part), "{debug}");
        }
    }

    #[test]
    fn restore_checks_only_the_calendar() {
        assert!(PartnerBirthday::restore(31, 12, Some(2099)).is_some());
        assert!(PartnerBirthday::restore(29, 2, None).is_some());
        assert!(PartnerBirthday::restore(29, 2, Some(2023)).is_none());
        assert!(PartnerBirthday::restore(31, 4, None).is_none());
    }
}
