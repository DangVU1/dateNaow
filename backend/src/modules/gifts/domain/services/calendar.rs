//! The occasion calendar (spec §7.3, P49, O11, O12): which holidays,
//! birthdays and anniversaries come next for one user, in Vietnam time, and
//! the gender rule for holiday reminders.

use std::fmt;

use chrono::{Datelike, Days, NaiveDate};

use crate::modules::gifts::domain::{Holiday, OccasionKey, OccasionKind};
use crate::modules::users::domain::Gender;

/// What the calendar needs about one user. No `Debug`: it holds the
/// partner's birthday.
#[derive(Clone, Copy)]
pub struct CalendarInput {
    /// Today in Vietnam time.
    pub today: NaiveDate,
    pub gender: Option<Gender>,
    /// O11, from `eligible_for_holidays`.
    pub holidays_eligible: bool,
    /// (day, month) from the user's own "Về người ấy" notes.
    pub partner_birthday: Option<(u32, u32)>,
    /// The couple's start date, only while linked.
    pub anniversary_on: Option<NaiveDate>,
}

/// The next occurrence of one occasion.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct CalendarOccasion {
    pub key: OccasionKey,
    pub kind: OccasionKind,
    pub date: NaiveDate,
}

/// Written by hand so the date (maybe a birthday) is never printed.
impl fmt::Debug for CalendarOccasion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CalendarOccasion")
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

/// O11(b): holiday reminders for a linked user, or one who wrote notes or a
/// birthday about the partner.
pub fn eligible_for_holidays(linked: bool, has_notes_or_birthday: bool) -> bool {
    linked || has_notes_or_birthday
}

/// Gender rule (spec §7.3): 8/3 and 20/10 never for women, 19/11 never for
/// men; other, prefer-not-to-say and unset get all three.
pub fn holiday_allowed_for(holiday: Holiday, gender: Option<Gender>) -> bool {
    !matches!(
        (holiday, gender),
        (
            Holiday::WomensDay | Holiday::VnWomensDay,
            Some(Gender::Female)
        ) | (Holiday::MensDay, Some(Gender::Male))
    )
}

/// `day`/`month` in `year`, with 29/2 on 28/2 in non-leap years; `None` for
/// any other invalid date.
pub fn yearly_on(day: u32, month: u32, year: i32) -> Option<NaiveDate> {
    if (day, month) == (29, 2) {
        return NaiveDate::from_ymd_opt(year, 2, 29)
            .or_else(|| NaiveDate::from_ymd_opt(year, 2, 28));
    }
    NaiveDate::from_ymd_opt(year, month, day)
}

/// The next occurrence of each occasion in [today, today + days], sorted by
/// date then key. `for_reminders`: apply the gender rule and
/// `holidays_eligible` (O11); otherwise every holiday (O12(a)). Birthday and
/// anniversary are the same in both.
pub fn upcoming(input: &CalendarInput, days: u32, for_reminders: bool) -> Vec<CalendarOccasion> {
    let today = input.today;
    // Overflow means no upper bound.
    let last = today.checked_add_days(Days::new(u64::from(days)));
    let in_range = |date: NaiveDate| last.is_none_or(|last| date <= last);
    let mut out = Vec::new();

    for &holiday in Holiday::ALL {
        if for_reminders && !(input.holidays_eligible && holiday_allowed_for(holiday, input.gender))
        {
            continue;
        }
        if let Some(date) = next_on_or_after(today, |year| holiday.date_in(year))
            && in_range(date)
            && let Some(key) = OccasionKey::holiday(holiday, date.year())
        {
            out.push(CalendarOccasion {
                key,
                kind: OccasionKind::Holiday(holiday),
                date,
            });
        }
    }

    if let Some((day, month)) = input.partner_birthday
        && let Some(date) = next_on_or_after(today, |year| yearly_on(day, month, year))
        && in_range(date)
    {
        out.push(CalendarOccasion {
            key: OccasionKey::birthday(date),
            kind: OccasionKind::Birthday,
            date,
        });
    }

    if let Some(start) = input.anniversary_on
        && let Some(date) = next_on_or_after(today, |year| {
            // Yearly from the year after the start date, never on it.
            (year > start.year())
                .then(|| yearly_on(start.day(), start.month(), year))
                .flatten()
        })
        && in_range(date)
    {
        out.push(CalendarOccasion {
            key: OccasionKey::anniversary(date),
            kind: OccasionKind::Anniversary,
            date,
        });
    }

    out.sort_by_cached_key(|occasion| (occasion.date, occasion.key.to_string()));
    out
}

/// This year's date if on or after `today`, else next year's.
fn next_on_or_after(
    today: NaiveDate,
    date_in: impl Fn(i32) -> Option<NaiveDate>,
) -> Option<NaiveDate> {
    let year = today.year();
    date_in(year)
        .filter(|date| *date >= today)
        .or_else(|| date_in(year.checked_add(1)?).filter(|date| *date >= today))
}

/// Whether a plan on `plan_date` (Vietnam time) is on this occasion's day;
/// Christmas also matches 25/12.
pub fn matches_plan_date(occasion: &CalendarOccasion, plan_date: NaiveDate) -> bool {
    plan_date == occasion.date
        || (occasion.kind == OccasionKind::Holiday(Holiday::Christmas)
            && occasion.date.succ_opt() == Some(plan_date))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::gifts::domain::{Holiday, OccasionKey, OccasionKind};
    use crate::modules::users::domain::Gender;
    use chrono::NaiveDate;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
    }

    fn input(today: NaiveDate) -> CalendarInput {
        CalendarInput {
            today,
            gender: None,
            holidays_eligible: true,
            partner_birthday: None,
            anniversary_on: None,
        }
    }

    fn keys(list: &[CalendarOccasion]) -> Vec<String> {
        list.iter().map(|o| o.key.to_string()).collect()
    }

    fn holidays(list: &[CalendarOccasion]) -> Vec<Holiday> {
        list.iter()
            .filter_map(|o| match o.kind {
                OccasionKind::Holiday(h) => Some(h),
                _ => None,
            })
            .collect()
    }

    const ALL_2027: [&str; 7] = [
        "valentine-2027-02-14",
        "womens_day-2027-03-08",
        "white_valentine-2027-03-14",
        "qixi-2027-08-08",
        "vn_womens_day-2027-10-20",
        "mens_day-2027-11-19",
        "christmas-2027-12-24",
    ];

    const GENDERS: [Option<Gender>; 5] = [
        Some(Gender::Male),
        Some(Gender::Female),
        Some(Gender::Other),
        Some(Gender::PreferNotToSay),
        None,
    ];

    #[test]
    fn fixed_holidays_fall_on_their_dates() {
        let list = upcoming(&input(date(2027, 1, 1)), 365, false);
        assert_eq!(keys(&list), ALL_2027);
        for occasion in &list {
            assert_eq!(occasion.key.kind(), occasion.kind);
            assert_eq!(occasion.key.date(), Some(occasion.date));
        }
        let dates: Vec<NaiveDate> = list.iter().map(|o| o.date).collect();
        assert_eq!(
            dates,
            [
                date(2027, 2, 14),
                date(2027, 3, 8),
                date(2027, 3, 14),
                date(2027, 8, 8),
                date(2027, 10, 20),
                date(2027, 11, 19),
                date(2027, 12, 24),
            ]
        );
    }

    #[test]
    fn upcoming_window_is_inclusive_on_both_ends() {
        let list = upcoming(&input(date(2027, 2, 14)), 0, false);
        assert_eq!(keys(&list), ["valentine-2027-02-14"]);
        let list = upcoming(&input(date(2027, 2, 7)), 7, false);
        assert_eq!(keys(&list), ["valentine-2027-02-14"]);
        let list = upcoming(&input(date(2027, 2, 7)), 6, false);
        assert!(list.is_empty(), "{:?}", keys(&list));
    }

    #[test]
    fn christmas_is_one_occasion_on_24_12_and_matches_plans_on_24_or_25() {
        let list = upcoming(&input(date(2027, 12, 1)), 60, false);
        assert_eq!(keys(&list), ["christmas-2027-12-24"]);
        let christmas = &list[0];
        assert_eq!(christmas.kind, OccasionKind::Holiday(Holiday::Christmas));
        assert_eq!(christmas.date, date(2027, 12, 24));

        assert!(matches_plan_date(christmas, date(2027, 12, 24)));
        assert!(matches_plan_date(christmas, date(2027, 12, 25)));
        assert!(!matches_plan_date(christmas, date(2027, 12, 23)));
        assert!(!matches_plan_date(christmas, date(2027, 12, 26)));
        assert!(!matches_plan_date(christmas, date(2028, 12, 25)));

        // On 25/12 this year's Christmas has passed: the next one is 24/12 next year.
        let list = upcoming(&input(date(2027, 12, 25)), 365, false);
        let christmases: Vec<String> = list
            .iter()
            .filter(|o| o.kind == OccasionKind::Holiday(Holiday::Christmas))
            .map(|o| o.key.to_string())
            .collect();
        assert_eq!(christmases, ["christmas-2028-12-24"]);
    }

    #[test]
    fn other_occasions_match_plans_only_on_their_own_day() {
        let mut with_birthday = input(date(2027, 1, 1));
        with_birthday.partner_birthday = Some((3, 5));
        let list = upcoming(&with_birthday, 365, false);
        let valentine = list
            .iter()
            .find(|o| o.kind == OccasionKind::Holiday(Holiday::Valentine))
            .expect("valentine listed");
        assert!(matches_plan_date(valentine, date(2027, 2, 14)));
        assert!(!matches_plan_date(valentine, date(2027, 2, 15)));
        let birthday = list
            .iter()
            .find(|o| o.kind == OccasionKind::Birthday)
            .expect("birthday listed");
        assert!(matches_plan_date(birthday, date(2027, 5, 3)));
        assert!(!matches_plan_date(birthday, date(2027, 5, 4)));
        assert!(!matches_plan_date(birthday, date(2028, 5, 3)));
    }

    #[test]
    fn male_never_gets_mens_day_female_never_gets_8_3_or_20_10() {
        let male = Some(Gender::Male);
        let female = Some(Gender::Female);
        assert!(!holiday_allowed_for(Holiday::MensDay, male));
        assert!(holiday_allowed_for(Holiday::WomensDay, male));
        assert!(holiday_allowed_for(Holiday::VnWomensDay, male));
        assert!(!holiday_allowed_for(Holiday::WomensDay, female));
        assert!(!holiday_allowed_for(Holiday::VnWomensDay, female));
        assert!(holiday_allowed_for(Holiday::MensDay, female));
        for holiday in [
            Holiday::Valentine,
            Holiday::WhiteValentine,
            Holiday::Christmas,
            Holiday::Qixi,
        ] {
            assert!(holiday_allowed_for(holiday, male), "{holiday}");
            assert!(holiday_allowed_for(holiday, female), "{holiday}");
        }

        let mut as_male = input(date(2027, 1, 1));
        as_male.gender = male;
        assert_eq!(
            holidays(&upcoming(&as_male, 365, true)),
            [
                Holiday::Valentine,
                Holiday::WomensDay,
                Holiday::WhiteValentine,
                Holiday::Qixi,
                Holiday::VnWomensDay,
                Holiday::Christmas,
            ]
        );
        let mut as_female = input(date(2027, 1, 1));
        as_female.gender = female;
        assert_eq!(
            holidays(&upcoming(&as_female, 365, true)),
            [
                Holiday::Valentine,
                Holiday::WhiteValentine,
                Holiday::Qixi,
                Holiday::MensDay,
                Holiday::Christmas,
            ]
        );
    }

    #[test]
    fn other_prefer_not_and_unset_get_all_three() {
        for gender in [Some(Gender::Other), Some(Gender::PreferNotToSay), None] {
            for holiday in Holiday::ALL {
                assert!(
                    holiday_allowed_for(*holiday, gender),
                    "{holiday} {gender:?}"
                );
            }
            let mut someone = input(date(2027, 1, 1));
            someone.gender = gender;
            assert_eq!(keys(&upcoming(&someone, 365, true)), ALL_2027, "{gender:?}");
        }
    }

    #[test]
    fn manual_list_shows_every_holiday_regardless_of_gender_and_eligibility() {
        for gender in GENDERS {
            for eligible in [true, false] {
                let mut someone = input(date(2027, 1, 1));
                someone.gender = gender;
                someone.holidays_eligible = eligible;
                assert_eq!(
                    keys(&upcoming(&someone, 365, false)),
                    ALL_2027,
                    "{gender:?} eligible={eligible}"
                );
            }
        }
    }

    #[test]
    fn birthday_on_29_02_falls_on_28_02_in_non_leap_years() {
        assert_eq!(yearly_on(29, 2, 2027), Some(date(2027, 2, 28)));
        assert_eq!(yearly_on(29, 2, 2028), Some(date(2028, 2, 29)));
        assert_eq!(yearly_on(29, 2, 2100), Some(date(2100, 2, 28)));
        assert_eq!(yearly_on(3, 5, 2027), Some(date(2027, 5, 3)));
        assert_eq!(yearly_on(30, 2, 2028), None);
        assert_eq!(yearly_on(31, 4, 2027), None);
        assert_eq!(yearly_on(0, 1, 2027), None);
        assert_eq!(yearly_on(1, 0, 2027), None);
        assert_eq!(yearly_on(1, 13, 2027), None);
        assert_eq!(yearly_on(32, 1, 2027), None);
        assert_eq!(yearly_on(1, 1, i32::MAX), None);

        let mut leapling = input(date(2027, 1, 1));
        leapling.holidays_eligible = false;
        leapling.partner_birthday = Some((29, 2));
        let list = upcoming(&leapling, 365, true);
        assert_eq!(keys(&list), ["birthday-2027-02-28"]);
        assert_eq!(list[0].kind, OccasionKind::Birthday);
        assert_eq!(list[0].date, date(2027, 2, 28));

        // 2027-03-01 + 365 days = 2028-02-29: the leap-year birthday is the last day in range.
        leapling.today = date(2027, 3, 1);
        assert_eq!(
            keys(&upcoming(&leapling, 365, true)),
            ["birthday-2028-02-29"]
        );

        leapling.partner_birthday = Some((31, 4));
        assert!(upcoming(&leapling, 365, true).is_empty());
    }

    #[test]
    fn anniversary_starts_the_year_after_and_needs_a_couple() {
        let mut couple = input(date(2026, 6, 1));
        couple.holidays_eligible = false;
        couple.anniversary_on = Some(date(2026, 6, 1));
        // Never on the start date itself; first one in the next year.
        let list = upcoming(&couple, 365, true);
        assert_eq!(keys(&list), ["anniversary-2027-06-01"]);
        assert_eq!(list[0].kind, OccasionKind::Anniversary);
        assert_eq!(list[0].date, date(2027, 6, 1));

        couple.today = date(2026, 5, 1);
        assert!(upcoming(&couple, 30, true).is_empty());
        assert!(
            upcoming(&couple, 30, false)
                .iter()
                .all(|o| o.kind != OccasionKind::Anniversary)
        );

        couple.today = date(2027, 6, 2);
        couple.anniversary_on = Some(date(2020, 6, 1));
        assert_eq!(
            keys(&upcoming(&couple, 365, true)),
            ["anniversary-2028-06-01"]
        );

        couple.today = date(2027, 1, 1);
        couple.anniversary_on = Some(date(2024, 2, 29));
        assert_eq!(
            keys(&upcoming(&couple, 365, true)),
            ["anniversary-2027-02-28"]
        );

        // No couple, no anniversary.
        couple.anniversary_on = None;
        assert!(upcoming(&couple, 365, true).is_empty());
    }

    #[test]
    fn upcoming_rolls_over_to_next_year_after_the_date() {
        let mut someone = input(date(2027, 2, 15));
        someone.partner_birthday = Some((14, 2));
        let list = upcoming(&someone, 365, false);
        // Same day: sorted by key, so the birthday comes before Valentine.
        assert_eq!(
            keys(&list),
            [
                "womens_day-2027-03-08",
                "white_valentine-2027-03-14",
                "qixi-2027-08-08",
                "vn_womens_day-2027-10-20",
                "mens_day-2027-11-19",
                "christmas-2027-12-24",
                "birthday-2028-02-14",
                "valentine-2028-02-14",
            ]
        );
    }

    #[test]
    fn no_holidays_when_not_eligible_but_birthday_still_listed() {
        let mut someone = input(date(2027, 1, 1));
        someone.gender = Some(Gender::Male);
        someone.holidays_eligible = false;
        someone.partner_birthday = Some((3, 5));
        assert_eq!(
            keys(&upcoming(&someone, 365, true)),
            ["birthday-2027-05-03"]
        );

        someone.holidays_eligible = true;
        let list = upcoming(&someone, 365, true);
        assert!(keys(&list).contains(&"birthday-2027-05-03".to_owned()));
        assert!(keys(&list).contains(&"valentine-2027-02-14".to_owned()));
    }

    #[test]
    fn eligibility_follows_o11() {
        assert!(eligible_for_holidays(true, true));
        assert!(eligible_for_holidays(true, false));
        assert!(eligible_for_holidays(false, true));
        assert!(!eligible_for_holidays(false, false));
    }

    #[test]
    fn qixi_is_missing_after_the_table() {
        let list = upcoming(&input(date(2035, 9, 1)), 365, false);
        assert!(holidays(&list).iter().all(|h| *h != Holiday::Qixi));
        assert!(keys(&list).contains(&"valentine-2036-02-14".to_owned()));
        assert_eq!(list.len(), 6);
    }

    #[test]
    fn huge_day_count_does_not_panic_and_keeps_one_entry_per_occasion() {
        let mut someone = input(date(2027, 1, 1));
        someone.partner_birthday = Some((3, 5));
        someone.anniversary_on = Some(date(2025, 6, 1));
        let list = upcoming(&someone, u32::MAX, false);
        assert_eq!(list.len(), 9);
        assert!(keys(&list).contains(&"birthday-2027-05-03".to_owned()));
        assert!(keys(&list).contains(&"anniversary-2027-06-01".to_owned()));
    }

    #[test]
    fn calendar_keys_are_valid_occasion_keys() {
        let mut someone = input(date(2027, 1, 1));
        someone.partner_birthday = Some((29, 2));
        someone.anniversary_on = Some(date(2024, 2, 29));
        for occasion in upcoming(&someone, 365, false) {
            let raw = occasion.key.to_string();
            assert_eq!(OccasionKey::parse(&raw), Ok(occasion.key), "{raw}");
        }
    }
}
