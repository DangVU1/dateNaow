//! Qixi (Thất tịch, 7th day of the 7th lunar month, Vietnam time) from the
//! table of plan 4 Appendix A, checked on 2026-12-12 against Vietnamese
//! lunar calendars and the Hong Kong Observatory (P49, P64: no lunar
//! calendar crate). Extend the table and the appendix after 2035; the
//! backend warns at start-up when next year is missing.

use chrono::NaiveDate;

/// First year in the table.
pub const FIRST_YEAR: i32 = 2026;
/// Last year in the table.
pub const LAST_YEAR: i32 = 2035;

/// (month, day) of Qixi for `FIRST_YEAR..=LAST_YEAR`, plan 4 Appendix A.
const TABLE: [(u32, u32); 10] = [
    (8, 19), // 2026
    (8, 8),  // 2027
    (8, 26), // 2028
    (8, 16), // 2029
    (8, 5),  // 2030
    (8, 24), // 2031
    (8, 12), // 2032
    (8, 1),  // 2033
    (8, 20), // 2034
    (8, 10), // 2035
];

const _: () = assert!(TABLE.len() as i64 == (LAST_YEAR - FIRST_YEAR + 1) as i64);

/// Qixi's solar date in `year`; `None` outside the table.
pub fn date(year: i32) -> Option<NaiveDate> {
    let index = usize::try_from(year.checked_sub(FIRST_YEAR)?).ok()?;
    let &(month, day) = TABLE.get(index)?;
    NaiveDate::from_ymd_opt(year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Datelike, NaiveDate};

    fn ymd(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
    }

    #[test]
    fn qixi_table_matches_appendix_a() {
        let appendix_a = [
            ymd(2026, 8, 19),
            ymd(2027, 8, 8),
            ymd(2028, 8, 26),
            ymd(2029, 8, 16),
            ymd(2030, 8, 5),
            ymd(2031, 8, 24),
            ymd(2032, 8, 12),
            ymd(2033, 8, 1),
            ymd(2034, 8, 20),
            ymd(2035, 8, 10),
        ];
        assert_eq!(FIRST_YEAR, 2026);
        assert_eq!(LAST_YEAR, 2035);
        for expected in appendix_a {
            assert_eq!(date(expected.year()), Some(expected));
        }
        for year in FIRST_YEAR..=LAST_YEAR {
            assert!(date(year).is_some(), "{year}");
        }
    }

    #[test]
    fn qixi_outside_table_is_none() {
        for year in [2025, 2036, 2040, 0, -1, i32::MIN, i32::MAX] {
            assert_eq!(date(year), None, "{year}");
        }
    }
}
