//! When the cat speaks (spec §7.3): reminders before a calendar occasion
//! (P50: early in T-7..T-4, late in T-3..T-1, never on the day) and random
//! gift suggestions for a date plan (P51: three equal windows from creation
//! to start time, one moment per window from SHA-256, at most once a
//! Vietnam day). Pure: `today` and `now` are parameters, so tests are the
//! fake clock.

use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::shared::time::vn_today;

/// Which reminder period `today` falls in (P50).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReminderStage {
    /// T-7 to T-4.
    Early,
    /// T-3 to T-1.
    Late,
}

/// `Some(stage)` when `today` is in T-7..T-4 (Early) or T-3..T-1 (Late).
pub fn reminder_stage(occasion_date: NaiveDate, today: NaiveDate) -> Option<ReminderStage> {
    match occasion_date.signed_duration_since(today).num_days() {
        4..=7 => Some(ReminderStage::Early),
        1..=3 => Some(ReminderStage::Late),
        _ => None,
    }
}

/// One user's state for one calendar occasion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReminderState {
    /// A visible plan on the day, or a gift budget for the occasion.
    pub prepared: bool,
    /// The user answered "Không": no more reminders for this occasion.
    pub dismissed: bool,
    pub early_shown: bool,
    pub late_shown: bool,
}

/// The reminder to show now; `days_left` is the real count. Never log it
/// next to its occasion: today + `days_left` can be the partner's birthday.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reminder {
    Early { days_left: u32 },
    LatePrepared { days_left: u32 },
    LateUnprepared { days_left: u32 },
}

/// The reminder due on `today`, if any (P50): early once when unprepared,
/// late once either way, nothing after "Không".
pub fn due_reminder(
    occasion_date: NaiveDate,
    today: NaiveDate,
    state: &ReminderState,
) -> Option<Reminder> {
    if state.dismissed {
        return None;
    }
    let stage = reminder_stage(occasion_date, today)?;
    let days_left = u32::try_from(occasion_date.signed_duration_since(today).num_days()).ok()?;
    match stage {
        ReminderStage::Early => {
            (!state.prepared && !state.early_shown).then_some(Reminder::Early { days_left })
        }
        ReminderStage::Late if state.late_shown => None,
        ReminderStage::Late if state.prepared => Some(Reminder::LatePrepared { days_left }),
        ReminderStage::Late => Some(Reminder::LateUnprepared { days_left }),
    }
}

/// A half-open time window [start, end).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

impl Window {
    fn contains(&self, now: DateTime<Utc>) -> bool {
        self.start <= now && now < self.end
    }
}

/// P51: [created_at, starts_at) in three equal windows, the last ending at
/// `starts_at` (spec amendment: windows end at the start time). All three
/// are empty at `starts_at` when it is not after `created_at`.
pub fn appearance_windows(created_at: DateTime<Utc>, starts_at: DateTime<Utc>) -> [Window; 3] {
    if starts_at <= created_at {
        let empty = Window {
            start: starts_at,
            end: starts_at,
        };
        return [empty; 3];
    }
    let third = starts_at.signed_duration_since(created_at) / 3;
    let first_end = created_at.checked_add_signed(third).unwrap_or(starts_at);
    let second_end = third
        .checked_mul(2)
        .and_then(|two_thirds| created_at.checked_add_signed(two_thirds))
        .unwrap_or(starts_at);
    [
        Window {
            start: created_at,
            end: first_end,
        },
        Window {
            start: first_end,
            end: second_end,
        },
        Window {
            start: second_end,
            end: starts_at,
        },
    ]
}

/// The moment in `window` for this plan, user and window index: start +
/// floor(length in µs × f / 2^64), with f the first 8 bytes (big-endian) of
/// SHA-256("gift-window" ‖ plan_id ‖ user_id ‖ index). No storage, no RNG.
pub fn window_moment(window: &Window, plan_id: Uuid, user_id: Uuid, index: u8) -> DateTime<Utc> {
    let Some(len) = window
        .end
        .signed_duration_since(window.start)
        .num_microseconds()
        .and_then(|len| u128::try_from(len).ok())
    else {
        return window.start;
    };
    let digest: [u8; 32] = Sha256::new()
        .chain_update(b"gift-window")
        .chain_update(plan_id.as_bytes())
        .chain_update(user_id.as_bytes())
        .chain_update([index])
        .finalize()
        .into();
    let Some(first) = digest.first_chunk::<8>() else {
        return window.start;
    };
    let fraction = u128::from(u64::from_be_bytes(*first));
    // len < 2^63 and fraction < 2^64, so the product fits in u128.
    let offset = (len * fraction) >> 64;
    i64::try_from(offset)
        .ok()
        .and_then(|offset| {
            window
                .start
                .checked_add_signed(TimeDelta::microseconds(offset))
        })
        .unwrap_or(window.start)
}

/// One user's random-suggestion state for one plan (P51).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AppearanceState {
    /// Earliest window still usable (0..=3); showing window i sets i + 1.
    pub next_window: u8,
    /// Vietnam day of the last appearance.
    pub last_on: Option<NaiveDate>,
    /// The user answered (chosen, own gift, no gift): no more appearances.
    pub resolved: bool,
}

/// `Some(index)` when the cat should appear at `now`: window `index`
/// contains `now`, `now` is at or after its moment, `index >= next_window`,
/// not shown today (Vietnam time), not answered, and before `starts_at`.
pub fn due_appearance(
    plan_id: Uuid,
    user_id: Uuid,
    created_at: DateTime<Utc>,
    starts_at: DateTime<Utc>,
    now: DateTime<Utc>,
    state: &AppearanceState,
) -> Option<u8> {
    if state.resolved || now >= starts_at || state.last_on == Some(vn_today(now)) {
        return None;
    }
    let windows = appearance_windows(created_at, starts_at);
    let (index, window) = (0u8..).zip(windows.iter()).find(|(_, w)| w.contains(now))?;
    (index >= state.next_window && now >= window_moment(window, plan_id, user_id, index))
        .then_some(index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::time::vn_today;
    use chrono::{DateTime, NaiveDate, TimeDelta, Utc};
    use uuid::Uuid;

    fn at(rfc3339: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(rfc3339)
            .expect("valid timestamp")
            .with_timezone(&Utc)
    }

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
    }

    fn us(n: i64) -> TimeDelta {
        TimeDelta::microseconds(n)
    }

    // ---- Reminders (P50). T = Valentine 2027. ----

    const T: (i32, u32, u32) = (2027, 2, 14);

    fn t() -> NaiveDate {
        date(T.0, T.1, T.2)
    }

    fn t_minus(days: i64) -> NaiveDate {
        t() - TimeDelta::days(days)
    }

    const FRESH: ReminderState = ReminderState {
        prepared: false,
        dismissed: false,
        early_shown: false,
        late_shown: false,
    };

    #[test]
    fn no_reminder_at_t_minus_8() {
        for days in [8, 9, 30, 365] {
            assert_eq!(reminder_stage(t(), t_minus(days)), None, "T-{days}");
            assert_eq!(due_reminder(t(), t_minus(days), &FRESH), None, "T-{days}");
        }
    }

    #[test]
    fn early_reminder_from_t_minus_7_to_t_minus_4_when_unprepared() {
        for days in 4..=7 {
            assert_eq!(
                reminder_stage(t(), t_minus(days)),
                Some(ReminderStage::Early),
                "T-{days}"
            );
            assert_eq!(
                due_reminder(t(), t_minus(days), &FRESH),
                Some(Reminder::Early {
                    days_left: days as u32
                }),
                "T-{days}"
            );
        }
    }

    #[test]
    fn no_early_reminder_when_prepared_or_dismissed_or_already_shown() {
        let today = t_minus(5);
        for state in [
            ReminderState {
                prepared: true,
                ..FRESH
            },
            ReminderState {
                dismissed: true,
                ..FRESH
            },
            ReminderState {
                early_shown: true,
                ..FRESH
            },
        ] {
            assert_eq!(due_reminder(t(), today, &state), None, "{state:?}");
        }
    }

    #[test]
    fn late_reminder_from_t_minus_3_to_t_minus_1() {
        for days in 1..=3 {
            assert_eq!(
                reminder_stage(t(), t_minus(days)),
                Some(ReminderStage::Late),
                "T-{days}"
            );
            let expected = Some(Reminder::LateUnprepared {
                days_left: days as u32,
            });
            assert_eq!(
                due_reminder(t(), t_minus(days), &FRESH),
                expected,
                "T-{days}"
            );
            // The early reminder having been shown does not stop the late one.
            let after_early = ReminderState {
                early_shown: true,
                ..FRESH
            };
            assert_eq!(due_reminder(t(), t_minus(days), &after_early), expected);
        }
    }

    #[test]
    fn late_reminder_says_ready_when_prepared_and_last_call_when_not() {
        let today = t_minus(2);
        let prepared = ReminderState {
            prepared: true,
            early_shown: true,
            ..FRESH
        };
        assert_eq!(
            due_reminder(t(), today, &prepared),
            Some(Reminder::LatePrepared { days_left: 2 })
        );
        assert_eq!(
            due_reminder(t(), today, &FRESH),
            Some(Reminder::LateUnprepared { days_left: 2 })
        );
        for state in [
            ReminderState {
                late_shown: true,
                ..prepared
            },
            ReminderState {
                late_shown: true,
                ..FRESH
            },
        ] {
            assert_eq!(due_reminder(t(), today, &state), None, "{state:?}");
        }
    }

    #[test]
    fn nothing_after_dismiss_even_in_late_window() {
        for days in 1..=7 {
            for prepared in [false, true] {
                let state = ReminderState {
                    prepared,
                    dismissed: true,
                    ..FRESH
                };
                assert_eq!(due_reminder(t(), t_minus(days), &state), None, "T-{days}");
            }
        }
    }

    #[test]
    fn nothing_on_the_day_and_after() {
        for today in [t(), t() + TimeDelta::days(1), t() + TimeDelta::days(30)] {
            assert_eq!(reminder_stage(t(), today), None, "{today}");
            assert_eq!(due_reminder(t(), today, &FRESH), None, "{today}");
            let prepared = ReminderState {
                prepared: true,
                ..FRESH
            };
            assert_eq!(due_reminder(t(), today, &prepared), None, "{today}");
        }
    }

    #[test]
    fn days_left_is_the_real_count() {
        assert_eq!(
            due_reminder(t(), t_minus(5), &FRESH),
            Some(Reminder::Early { days_left: 5 })
        );
        assert_eq!(
            due_reminder(t(), t_minus(1), &FRESH),
            Some(Reminder::LateUnprepared { days_left: 1 })
        );
        // Across a month and a year boundary.
        assert_eq!(
            due_reminder(date(2027, 3, 2), date(2027, 2, 25), &FRESH),
            Some(Reminder::Early { days_left: 5 })
        );
        assert_eq!(
            due_reminder(date(2028, 1, 2), date(2027, 12, 30), &FRESH),
            Some(Reminder::LateUnprepared { days_left: 3 })
        );
    }

    // ---- Random suggestions (P51). ----

    // Monday 2026-12-14 08:00 to Saturday 2026-12-19 19:00, Vietnam time:
    // 131 h, so each window is 131 / 3 h = 43 h 40 min.
    const CREATED: &str = "2026-12-14T08:00:00+07:00";
    const STARTS: &str = "2026-12-19T19:00:00+07:00";

    fn plan() -> Uuid {
        Uuid::parse_str("0193a3f4-7b2c-7d4e-8f10-123456789abc").expect("valid uuid")
    }

    fn user_a() -> Uuid {
        Uuid::parse_str("0193a3f4-0000-7000-8000-00000000000a").expect("valid uuid")
    }

    fn user_b() -> Uuid {
        Uuid::parse_str("0193a3f4-0000-7000-8000-00000000000b").expect("valid uuid")
    }

    const UNSEEN: AppearanceState = AppearanceState {
        next_window: 0,
        last_on: None,
        resolved: false,
    };

    /// A state after showing window `next_window - 1` long ago, so the
    /// once-a-day rule does not interfere.
    fn used_up_to(next_window: u8) -> AppearanceState {
        AppearanceState {
            next_window,
            last_on: Some(date(2026, 12, 1)),
            resolved: false,
        }
    }

    fn moments(windows: &[Window; 3], user: Uuid) -> [DateTime<Utc>; 3] {
        [0u8, 1, 2].map(|i| window_moment(&windows[usize::from(i)], plan(), user, i))
    }

    fn due(now: DateTime<Utc>, state: &AppearanceState) -> Option<u8> {
        due_appearance(plan(), user_a(), at(CREATED), at(STARTS), now, state)
    }

    #[test]
    fn windows_split_creation_to_start_time_in_three() {
        let windows = appearance_windows(at(CREATED), at(STARTS));
        assert_eq!(
            windows,
            [
                Window {
                    start: at("2026-12-14T08:00:00+07:00"),
                    end: at("2026-12-16T03:40:00+07:00"),
                },
                Window {
                    start: at("2026-12-16T03:40:00+07:00"),
                    end: at("2026-12-17T23:20:00+07:00"),
                },
                Window {
                    start: at("2026-12-17T23:20:00+07:00"),
                    end: at("2026-12-19T19:00:00+07:00"),
                },
            ]
        );
        for window in &windows {
            assert_eq!(window.end - window.start, TimeDelta::minutes(43 * 60 + 40));
        }
    }

    #[test]
    fn windows_cover_the_span_when_it_does_not_divide_by_three() {
        let created = at("2027-01-01T00:00:00Z");
        let starts = created + TimeDelta::seconds(10);
        let [w0, w1, w2] = appearance_windows(created, starts);
        assert_eq!(w0.start, created);
        assert_eq!(w0.end, w1.start);
        assert_eq!(w1.end, w2.start);
        assert_eq!(w2.end, starts);
        assert_eq!(w0.end - w0.start, w1.end - w1.start);
        assert!(w2.end - w2.start >= w0.end - w0.start);
    }

    #[test]
    fn windows_are_empty_when_start_time_is_not_after_creation() {
        let created = at("2027-01-01T10:00:00+07:00");
        for starts in [created, created - TimeDelta::hours(1)] {
            let empty = Window {
                start: starts,
                end: starts,
            };
            assert_eq!(appearance_windows(created, starts), [empty; 3]);
            for now in [
                created - TimeDelta::hours(2),
                created,
                created + TimeDelta::hours(1),
            ] {
                assert_eq!(
                    due_appearance(plan(), user_a(), created, starts, now, &UNSEEN),
                    None
                );
            }
        }
    }

    #[test]
    fn window_moment_is_deterministic_inside_its_window_and_differs_per_user() {
        let windows = appearance_windows(at(CREATED), at(STARTS));
        let a = moments(&windows, user_a());
        let b = moments(&windows, user_b());
        assert_eq!(a, moments(&windows, user_a()));
        for i in 0..3 {
            assert!(windows[i].start <= a[i] && a[i] < windows[i].end, "a {i}");
            assert!(windows[i].start <= b[i] && b[i] < windows[i].end, "b {i}");
            assert_ne!(a[i], b[i], "window {i}");
        }
        // Different plans give different moments too.
        let other_plan = Uuid::parse_str("0193a3f4-7b2c-7d4e-8f10-123456789abd").expect("uuid");
        assert_ne!(window_moment(&windows[0], other_plan, user_a(), 0), a[0]);
    }

    #[test]
    fn window_moment_matches_hand_computed_sha256() {
        // f = first 8 bytes (big-endian) of SHA-256("gift-window" ‖ plan ‖ user ‖ [i]),
        // computed outside Rust for plan = 1, user = 2 (Uuid::from_u128):
        // i=0: 0x1ce123059e7d0a9d, i=1: 0xe0bc08c4dec72662, i=2: 0x562b90914fbf86ce.
        let plan = Uuid::from_u128(1);
        let user = Uuid::from_u128(2);
        let start = at("2027-01-01T00:00:00Z");
        let one_second = Window {
            start,
            end: start + TimeDelta::seconds(1),
        };
        // floor(1_000_000 µs × f / 2^64)
        assert_eq!(
            window_moment(&one_second, plan, user, 0),
            start + us(112_810)
        );
        assert_eq!(
            window_moment(&one_second, plan, user, 1),
            start + us(877_869)
        );
        assert_eq!(
            window_moment(&one_second, plan, user, 2),
            start + us(336_602)
        );
        // floor(157_200_000_000 µs (43 h 40 min) × f / 2^64)
        let long = Window {
            start,
            end: start + TimeDelta::minutes(43 * 60 + 40),
        };
        assert_eq!(
            window_moment(&long, plan, user, 0),
            start + us(17_733_781_519)
        );
        assert_eq!(
            window_moment(&long, plan, user, 1),
            start + us(138_001_034_312)
        );
    }

    #[test]
    fn window_moment_stays_inside_any_window() {
        let start = at("2027-01-01T00:00:00Z");
        let empty = Window { start, end: start };
        let tiny = Window {
            start,
            end: start + us(1),
        };
        let decade = Window {
            start,
            end: start + TimeDelta::days(3653),
        };
        for n in 0..200u128 {
            let plan = Uuid::from_u128(n);
            let user = Uuid::from_u128(n * 7919 + 1);
            for index in 0..3u8 {
                assert_eq!(window_moment(&empty, plan, user, index), start);
                assert_eq!(window_moment(&tiny, plan, user, index), start);
                let moment = window_moment(&decade, plan, user, index);
                assert!(decade.start <= moment && moment < decade.end);
            }
        }
    }

    #[test]
    fn appears_once_per_window_after_its_moment() {
        let windows = appearance_windows(at(CREATED), at(STARTS));
        let m = moments(&windows, user_a());

        assert_eq!(due(at(CREATED) - us(1), &UNSEEN), None);
        if m[0] > windows[0].start {
            assert_eq!(due(m[0] - us(1), &UNSEEN), None);
        }
        assert_eq!(due(m[0], &UNSEEN), Some(0));
        assert_eq!(due(windows[0].end - us(1), &UNSEEN), Some(0));
        // Shown in window 0: nothing more there.
        assert_eq!(due(windows[0].end - us(1), &used_up_to(1)), None);
        // At the exact boundary `now` belongs to window 1.
        assert_ne!(due(windows[1].start, &UNSEEN), Some(0));

        if m[1] > windows[1].start {
            assert_eq!(due(m[1] - us(1), &used_up_to(1)), None);
        }
        assert_eq!(due(m[1], &used_up_to(1)), Some(1));
        assert_eq!(due(windows[1].end - us(1), &used_up_to(1)), Some(1));
        assert_eq!(due(windows[1].end - us(1), &used_up_to(2)), None);

        assert_eq!(due(m[2], &used_up_to(2)), Some(2));
        assert_eq!(due(windows[2].end - us(1), &used_up_to(2)), Some(2));
        assert_eq!(due(windows[2].end - us(1), &used_up_to(3)), None);
    }

    #[test]
    fn missed_window_is_skipped_not_carried_over() {
        let windows = appearance_windows(at(CREATED), at(STARTS));
        let m = moments(&windows, user_a());

        // Never opened the app in window 0: window 1 shows as itself.
        assert_eq!(due(m[1], &UNSEEN), Some(1));
        // Window 0 is not reopened later in window 1 or 2.
        assert_ne!(due(windows[1].end - us(1), &UNSEEN), Some(0));
        assert_ne!(due(windows[2].end - us(1), &UNSEEN), Some(0));
        // Missed window 1: window 2 waits for its own moment.
        if m[2] > windows[2].start {
            assert_eq!(due(windows[2].start, &used_up_to(1)), None);
            assert_eq!(due(m[2] - us(1), &used_up_to(1)), None);
        }
        assert_eq!(due(m[2], &used_up_to(1)), Some(2));
    }

    #[test]
    fn at_most_once_per_vn_day() {
        // Created Monday 20:00, starts Tuesday 08:00 (Vietnam): windows of 4 h,
        // [20:00, 24:00) Monday, [00:00, 04:00) and [04:00, 08:00) Tuesday.
        let created = at("2026-12-14T20:00:00+07:00");
        let starts = at("2026-12-15T08:00:00+07:00");
        let windows = appearance_windows(created, starts);
        assert_eq!(windows[1].start, at("2026-12-15T00:00:00+07:00"));
        assert_eq!(windows[2].start, at("2026-12-15T04:00:00+07:00"));
        let m = moments(&windows, user_a());
        let due_at = |now, state: &AppearanceState| {
            due_appearance(plan(), user_a(), created, starts, now, state)
        };

        assert_eq!(due_at(m[0], &UNSEEN), Some(0));
        let shown_monday = AppearanceState {
            next_window: 1,
            last_on: Some(vn_today(m[0])),
            resolved: false,
        };
        assert_eq!(vn_today(m[0]), date(2026, 12, 14));
        // A new Vietnam day: window 1 may show.
        assert_eq!(due_at(m[1], &shown_monday), Some(1));
        let shown_tuesday = AppearanceState {
            next_window: 2,
            last_on: Some(date(2026, 12, 15)),
            resolved: false,
        };
        assert_eq!(due_at(m[2], &shown_tuesday), None);
        assert_eq!(due_at(starts - us(1), &shown_tuesday), None);

        // Same-day plan, 10:00 to 19:00: at most one appearance.
        let created = at("2026-12-14T10:00:00+07:00");
        let starts = at("2026-12-14T19:00:00+07:00");
        let windows = appearance_windows(created, starts);
        let m = moments(&windows, user_a());
        let shown_today = AppearanceState {
            next_window: 1,
            last_on: Some(date(2026, 12, 14)),
            resolved: false,
        };
        for now in [m[1], m[2], starts - us(1)] {
            assert_eq!(
                due_appearance(plan(), user_a(), created, starts, now, &shown_today),
                None
            );
        }

        // The day is Vietnam's, not UTC's: 05:00-08:00 on 14/12 (Vietnam) starts on
        // 13/12 in UTC. Window 1 is [06:00, 07:00) Vietnam = [23:00, 24:00) UTC on 13/12.
        let created = at("2026-12-14T05:00:00+07:00");
        let starts = at("2026-12-14T08:00:00+07:00");
        let windows = appearance_windows(created, starts);
        let m1 = window_moment(&windows[1], plan(), user_a(), 1);
        assert_eq!(m1.date_naive(), date(2026, 12, 13));
        assert_eq!(
            due_appearance(plan(), user_a(), created, starts, m1, &shown_today),
            None
        );
    }

    #[test]
    fn at_most_three_and_none_after_answer_or_start_time() {
        let windows = appearance_windows(at(CREATED), at(STARTS));
        let m = moments(&windows, user_a());

        for now in [m[0], m[1], m[2], windows[2].end - us(1)] {
            assert_eq!(due(now, &used_up_to(3)), None);
            let answered = AppearanceState {
                resolved: true,
                ..UNSEEN
            };
            assert_eq!(due(now, &answered), None);
        }
        for now in [at(STARTS), at(STARTS) + TimeDelta::hours(1)] {
            assert_eq!(due(now, &UNSEEN), None);
            assert_eq!(due(now, &used_up_to(2)), None);
        }

        // Opening the app every 10 minutes: never more than three, in order.
        let mut state = UNSEEN;
        let mut shown = Vec::new();
        let mut now = at(CREATED);
        while now < at(STARTS) + TimeDelta::hours(2) {
            if let Some(i) = due(now, &state) {
                shown.push(i);
                state = AppearanceState {
                    next_window: i + 1,
                    last_on: Some(vn_today(now)),
                    resolved: false,
                };
            }
            now += TimeDelta::minutes(10);
        }
        // Each 43 h 40 min window holds a fresh Vietnam day after its moment.
        assert_eq!(shown, [0, 1, 2]);
    }

    #[test]
    fn changed_start_time_recomputes_windows_but_keeps_count() {
        // Start moved one week later: 299 h, windows of 99 h 40 min.
        let later = at("2026-12-26T19:00:00+07:00");
        let windows = appearance_windows(at(CREATED), later);
        assert_eq!(
            windows,
            [
                Window {
                    start: at("2026-12-14T08:00:00+07:00"),
                    end: at("2026-12-18T11:40:00+07:00"),
                },
                Window {
                    start: at("2026-12-18T11:40:00+07:00"),
                    end: at("2026-12-22T15:20:00+07:00"),
                },
                Window {
                    start: at("2026-12-22T15:20:00+07:00"),
                    end: at("2026-12-26T19:00:00+07:00"),
                },
            ]
        );
        let m = moments(&windows, user_a());
        let due_later = |now, state: &AppearanceState| {
            due_appearance(plan(), user_a(), at(CREATED), later, now, state)
        };
        // Window 0 was already used under the old start time: not reopened.
        assert_eq!(due_later(m[0], &used_up_to(1)), None);
        assert_eq!(due_later(m[1], &used_up_to(1)), Some(1));
        // Three already shown: none under the new start time either.
        for now in [m[0], m[1], m[2]] {
            assert_eq!(due_later(now, &used_up_to(3)), None);
        }

        // Start moved earlier: 59 h, windows of 19 h 40 min.
        let earlier = at("2026-12-16T19:00:00+07:00");
        let windows = appearance_windows(at(CREATED), earlier);
        assert_eq!(windows[0].end, at("2026-12-15T03:40:00+07:00"));
        assert_eq!(windows[1].end, at("2026-12-15T23:20:00+07:00"));
        assert_eq!(windows[2].end, earlier);
        let m = moments(&windows, user_a());
        let due_earlier = |now, state: &AppearanceState| {
            due_appearance(plan(), user_a(), at(CREATED), earlier, now, state)
        };
        assert_eq!(due_earlier(m[2], &used_up_to(2)), Some(2));
        assert_eq!(due_earlier(m[1], &used_up_to(2)), None);
        assert_eq!(due_earlier(earlier, &used_up_to(2)), None);
    }
}
