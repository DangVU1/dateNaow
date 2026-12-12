//! Holidays the cat knows (spec §7.3, P49): fixed solar dates, except Qixi,
//! which comes from the table of plan 4 Appendix A.

use chrono::NaiveDate;

use crate::modules::gifts::domain::services::qixi;

code_enum! {
    /// A holiday occasion, with its code in occasion keys and gift ideas.
    pub enum Holiday / ParseHolidayError ("holiday") {
        /// 14/2.
        Valentine => "valentine",
        /// 14/3.
        WhiteValentine => "white_valentine",
        /// 8/3, never reminded to women.
        WomensDay => "womens_day",
        /// 20/10, never reminded to women.
        VnWomensDay => "vn_womens_day",
        /// 19/11, never reminded to men.
        MensDay => "mens_day",
        /// One occasion for 24 and 25/12, dated 24/12.
        Christmas => "christmas",
        /// Thất tịch, from the table in `qixi` (2026-2035).
        Qixi => "qixi",
    }
}

impl Holiday {
    /// The holiday's date in `year`; `None` for Qixi outside the table or a
    /// year chrono cannot represent.
    pub fn date_in(self, year: i32) -> Option<NaiveDate> {
        let (month, day) = match self {
            Self::Valentine => (2, 14),
            Self::WhiteValentine => (3, 14),
            Self::WomensDay => (3, 8),
            Self::VnWomensDay => (10, 20),
            Self::MensDay => (11, 19),
            Self::Christmas => (12, 24),
            Self::Qixi => return qixi::date(year),
        };
        NaiveDate::from_ymd_opt(year, month, day)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
    }

    #[test]
    fn holiday_codes_round_trip() {
        for holiday in Holiday::ALL {
            assert_eq!(holiday.as_str().parse::<Holiday>(), Ok(*holiday));
            assert_eq!(holiday.to_string(), holiday.as_str());
        }
        let codes: Vec<&str> = Holiday::ALL.iter().map(|h| h.as_str()).collect();
        assert_eq!(
            codes,
            [
                "valentine",
                "white_valentine",
                "womens_day",
                "vn_womens_day",
                "mens_day",
                "christmas",
                "qixi",
            ]
        );
        assert_eq!("Valentine".parse::<Holiday>(), Err(ParseHolidayError));
        assert_eq!("birthday".parse::<Holiday>(), Err(ParseHolidayError));
        assert_eq!("".parse::<Holiday>(), Err(ParseHolidayError));
    }

    #[test]
    fn holiday_dates_in_a_year() {
        let cases = [
            (Holiday::Valentine, date(2027, 2, 14)),
            (Holiday::WhiteValentine, date(2027, 3, 14)),
            (Holiday::WomensDay, date(2027, 3, 8)),
            (Holiday::VnWomensDay, date(2027, 10, 20)),
            (Holiday::MensDay, date(2027, 11, 19)),
            (Holiday::Christmas, date(2027, 12, 24)),
            (Holiday::Qixi, date(2027, 8, 8)),
        ];
        for (holiday, expected) in cases {
            assert_eq!(holiday.date_in(2027), Some(expected), "{holiday}");
        }
        assert_eq!(Holiday::Qixi.date_in(2036), None);
        assert_eq!(Holiday::Qixi.date_in(2025), None);
        assert_eq!(Holiday::Valentine.date_in(2036), Some(date(2036, 2, 14)));
        assert_eq!(Holiday::Christmas.date_in(i32::MAX), None);
    }
}
