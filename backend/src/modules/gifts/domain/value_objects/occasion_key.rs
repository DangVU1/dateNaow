//! Occasion keys (P49): `{holiday}-YYYY-MM-DD`, `birthday-YYYY-MM-DD`,
//! `anniversary-YYYY-MM-DD`, `plan-{uuid}` and `casual-YYYY-MM-DD`. A key
//! carries a date, so this year's and next year's occasion are two
//! occasions. A birthday key holds the partner's birthday: keys travel in
//! bodies only, never in paths, queries or logs (P59), and `Debug` never
//! prints the date or the plan id.

use std::fmt;

use chrono::{Datelike, NaiveDate};
use uuid::Uuid;

use crate::modules::gifts::domain::{Holiday, OccasionKind};

/// Returned for a key that is not canonical, too long, or names a date that
/// is not the occasion's. Never carries the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("invalid occasion key")]
pub struct InvalidKey;

/// One occasion of one user: kind and date (no date for a plan, whose date
/// can change). Built only through the constructors or `parse`, so a
/// holiday key always falls on that holiday.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct OccasionKey {
    kind: OccasionKind,
    date: Option<NaiveDate>,
}

impl OccasionKey {
    /// Longest accepted key, in bytes.
    pub const MAX_LEN: usize = 60;

    /// The holiday's occasion in `year`; `None` when it has no date that year.
    pub fn holiday(holiday: Holiday, year: i32) -> Option<Self> {
        holiday.date_in(year).map(|date| Self {
            kind: OccasionKind::Holiday(holiday),
            date: Some(date),
        })
    }

    /// The partner's birthday on `date`.
    pub fn birthday(date: NaiveDate) -> Self {
        Self {
            kind: OccasionKind::Birthday,
            date: Some(date),
        }
    }

    /// The couple's anniversary on `date`.
    pub fn anniversary(date: NaiveDate) -> Self {
        Self {
            kind: OccasionKind::Anniversary,
            date: Some(date),
        }
    }

    /// A casual date on `date`.
    pub fn casual(date: NaiveDate) -> Self {
        Self {
            kind: OccasionKind::Casual,
            date: Some(date),
        }
    }

    /// The date plan `plan_id`.
    pub fn plan(plan_id: Uuid) -> Self {
        Self {
            kind: OccasionKind::Plan(plan_id),
            date: None,
        }
    }

    pub fn kind(&self) -> OccasionKind {
        self.kind
    }

    /// The occasion's date; `None` for a plan.
    pub fn date(&self) -> Option<NaiveDate> {
        self.date
    }

    /// Parses a canonical key: the result's `to_string()` equals `raw`.
    pub fn parse(raw: &str) -> Result<Self, InvalidKey> {
        if raw.len() > Self::MAX_LEN {
            return Err(InvalidKey);
        }
        let key = Self::parse_loose(raw).ok_or(InvalidKey)?;
        if key.to_string() != raw {
            return Err(InvalidKey);
        }
        Ok(key)
    }

    /// Reads a key without the canonical-form check done by `parse`.
    fn parse_loose(raw: &str) -> Option<Self> {
        if let Some(id) = raw.strip_prefix("plan-") {
            return Uuid::parse_str(id).ok().map(Self::plan);
        }
        let (prefix, date) = raw.split_once('-')?;
        let date = NaiveDate::parse_from_str(date, "%Y-%m-%d").ok()?;
        match prefix {
            "birthday" => Some(Self::birthday(date)),
            "anniversary" => Some(Self::anniversary(date)),
            "casual" => Some(Self::casual(date)),
            code => {
                let holiday = code.parse::<Holiday>().ok()?;
                Self::holiday(holiday, date.year()).filter(|key| key.date == Some(date))
            }
        }
    }
}

impl fmt::Display for OccasionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.kind, self.date) {
            (OccasionKind::Plan(id), _) => write!(f, "plan-{id}"),
            (kind, Some(date)) => write!(f, "{}-{}", kind.name(), date.format("%Y-%m-%d")),
            (kind, None) => f.write_str(kind.name()),
        }
    }
}

/// Written by hand: a birthday key holds the partner's birthday and a plan
/// key a plan id, so only the kind's name is printed.
impl fmt::Debug for OccasionKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OccasionKey")
            .field("kind", &self.kind.name())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::gifts::domain::{Holiday, OccasionKind};
    use chrono::NaiveDate;
    use uuid::Uuid;

    const PLAN_ID: &str = "0193a3f4-7b2c-7d4e-8f10-123456789abc";

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
    }

    fn plan_id() -> Uuid {
        Uuid::parse_str(PLAN_ID).expect("valid uuid")
    }

    #[test]
    fn keys_round_trip_and_reject_garbage() {
        let plan_key = format!("plan-{PLAN_ID}");
        let valid = [
            "valentine-2027-02-14",
            "white_valentine-2027-03-14",
            "womens_day-2027-03-08",
            "vn_womens_day-2027-10-20",
            "mens_day-2027-11-19",
            "christmas-2026-12-24",
            "qixi-2027-08-08",
            "birthday-2027-05-03",
            "birthday-2027-02-28",
            "birthday-2028-02-29",
            "anniversary-2027-06-01",
            "casual-2026-12-12",
            plan_key.as_str(),
        ];
        for raw in valid {
            let key = OccasionKey::parse(raw).unwrap_or_else(|_| panic!("{raw} parses"));
            assert_eq!(key.to_string(), raw);
            assert_eq!(OccasionKey::parse(&key.to_string()), Ok(key));
        }

        let garbage = [
            "",
            "valentine",
            "valentine-",
            "birthday-2027-02-30",
            "birthday-2027-02-29",
            "birthday-2027-13-01",
            "birthday-2027-00-10",
            "birthday-2027-5-3",
            "birthday-2027-05-3",
            "birthday-27-05-03",
            "birthday-+2027-05-03",
            "birthday-2027-05-03-01",
            "birthday-2027/05/03",
            "birthday_2027-05-03",
            " birthday-2027-05-03",
            "birthday-2027-05-03 ",
            "Birthday-2027-05-03",
            "Valentine-2027-02-14",
            "unknown-2027-05-03",
            "holiday-2027-02-14",
            "casual",
            "casual-",
            "plan",
            "plan-",
            "plan-not-a-uuid",
            "plan-2027-05-03",
            "plan-0193a3f4-7b2c-7d4e-8f10-123456789ABC",
            "plan-{0193a3f4-7b2c-7d4e-8f10-123456789abc}",
            "plan-0193a3f47b2c7d4e8f10123456789abc",
            "plan-urn:uuid:0193a3f4-7b2c-7d4e-8f10-123456789abc",
            "PLAN-0193a3f4-7b2c-7d4e-8f10-123456789abc",
        ];
        for raw in garbage {
            assert_eq!(OccasionKey::parse(raw), Err(InvalidKey), "{raw:?}");
        }
    }

    #[test]
    fn holiday_keys_must_fall_on_that_holiday() {
        for raw in [
            "valentine-2027-02-15",
            "white_valentine-2027-02-14",
            "womens_day-2027-10-20",
            "vn_womens_day-2027-03-08",
            "mens_day-2027-11-20",
            "christmas-2026-12-25",
            "qixi-2027-08-09",
            "qixi-2026-08-08",
            "qixi-2040-08-10",
            "qixi-2025-08-29",
        ] {
            assert_eq!(OccasionKey::parse(raw), Err(InvalidKey), "{raw}");
        }
        for (raw, expected) in [
            ("qixi-2026-08-19", date(2026, 8, 19)),
            ("qixi-2033-08-01", date(2033, 8, 1)),
            ("qixi-2035-08-10", date(2035, 8, 10)),
        ] {
            let key = OccasionKey::parse(raw).expect("qixi from the table");
            assert_eq!(key.kind(), OccasionKind::Holiday(Holiday::Qixi));
            assert_eq!(key.date(), Some(expected));
        }
    }

    #[test]
    fn keys_expose_their_kind_and_date() {
        let cases = [
            (
                "valentine-2027-02-14",
                OccasionKind::Holiday(Holiday::Valentine),
                date(2027, 2, 14),
            ),
            (
                "christmas-2027-12-24",
                OccasionKind::Holiday(Holiday::Christmas),
                date(2027, 12, 24),
            ),
            (
                "birthday-2027-05-03",
                OccasionKind::Birthday,
                date(2027, 5, 3),
            ),
            (
                "anniversary-2027-06-01",
                OccasionKind::Anniversary,
                date(2027, 6, 1),
            ),
            (
                "casual-2026-12-12",
                OccasionKind::Casual,
                date(2026, 12, 12),
            ),
        ];
        for (raw, kind, on) in cases {
            let key = OccasionKey::parse(raw).expect("valid key");
            assert_eq!(key.kind(), kind, "{raw}");
            assert_eq!(key.date(), Some(on), "{raw}");
        }

        let key = OccasionKey::parse(&format!("plan-{PLAN_ID}")).expect("plan key");
        assert_eq!(key.kind(), OccasionKind::Plan(plan_id()));
        assert_eq!(key.date(), None);
    }

    #[test]
    fn constructors_build_canonical_keys() {
        assert_eq!(
            OccasionKey::holiday(Holiday::Valentine, 2027).map(|k| k.to_string()),
            Some("valentine-2027-02-14".to_owned())
        );
        assert_eq!(
            OccasionKey::holiday(Holiday::Qixi, 2027).map(|k| k.to_string()),
            Some("qixi-2027-08-08".to_owned())
        );
        assert_eq!(OccasionKey::holiday(Holiday::Qixi, 2036), None);
        assert_eq!(
            OccasionKey::birthday(date(2027, 5, 3)).to_string(),
            "birthday-2027-05-03"
        );
        assert_eq!(
            OccasionKey::anniversary(date(2027, 6, 1)).to_string(),
            "anniversary-2027-06-01"
        );
        assert_eq!(
            OccasionKey::casual(date(2026, 12, 12)).to_string(),
            "casual-2026-12-12"
        );
        assert_eq!(
            OccasionKey::plan(plan_id()).to_string(),
            format!("plan-{PLAN_ID}")
        );
    }

    #[test]
    fn keys_over_60_chars_are_rejected() {
        assert_eq!(OccasionKey::MAX_LEN, 60);
        let long = format!("plan-{PLAN_ID}{}", "0".repeat(OccasionKey::MAX_LEN));
        assert!(long.len() > OccasionKey::MAX_LEN);
        assert_eq!(OccasionKey::parse(&long), Err(InvalidKey));
        let long = format!("birthday-{}", "2".repeat(60));
        assert_eq!(OccasionKey::parse(&long), Err(InvalidKey));
    }

    #[test]
    fn invalid_key_error_never_echoes_the_input() {
        let err = OccasionKey::parse("birthday-2027-02-30").expect_err("invalid date");
        assert_eq!(err.to_string(), "invalid occasion key");
        assert!(!format!("{err:?}").contains("2027"));
    }

    #[test]
    fn debug_does_not_print_the_date() {
        let birthday = OccasionKey::birthday(date(2027, 5, 3));
        assert_eq!(
            format!("{birthday:?}"),
            r#"OccasionKey { kind: "birthday", .. }"#
        );
        assert_eq!(
            format!("{:?}", OccasionKey::anniversary(date(2027, 6, 1))),
            r#"OccasionKey { kind: "anniversary", .. }"#
        );
        assert_eq!(
            format!("{:?}", OccasionKey::casual(date(2026, 12, 12))),
            r#"OccasionKey { kind: "casual", .. }"#
        );
        let valentine = OccasionKey::holiday(Holiday::Valentine, 2027).expect("valentine");
        assert_eq!(
            format!("{valentine:?}"),
            r#"OccasionKey { kind: "valentine", .. }"#
        );

        let plan = OccasionKey::plan(plan_id());
        assert_eq!(format!("{plan:?}"), r#"OccasionKey { kind: "plan", .. }"#);

        for key in [birthday, plan] {
            for shown in [format!("{key:?}"), format!("{key:#?}")] {
                assert!(!shown.contains("2027"), "{shown}");
                assert!(!shown.contains("05"), "{shown}");
                assert!(!shown.contains("0193a3f4"), "{shown}");
            }
        }
    }
}
