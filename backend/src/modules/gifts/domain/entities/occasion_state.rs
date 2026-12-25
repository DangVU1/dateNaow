//! One user's state for one occasion (P58): a row of `gift_occasions`. The
//! plan id and the date come from the key. Private to that user (P63):
//! `Debug` prints only the occasion kind, flags and counters, never the key's
//! date or plan id, the budget or the gift keys.

use std::fmt;

use chrono::NaiveDate;

use crate::modules::gifts::domain::{
    AppearanceState, GiftAnswer, GiftKey, OccasionKey, ReminderState,
};

#[derive(Clone, PartialEq, Eq)]
pub struct OccasionState {
    pub key: OccasionKey,
    /// The gift budget of a calendar or casual occasion. Always `None` for a
    /// plan: its budget lives in `date_plan_gift_budgets` (P32, P58).
    pub budget_vnd: Option<i64>,
    pub early_shown: bool,
    pub late_shown: bool,
    /// The user answered "Không" to a reminder.
    pub dismissed: bool,
    pub answer: Option<GiftAnswer>,
    /// Earliest random-suggestion window still usable (0..=3, P51).
    pub next_window: u8,
    /// Vietnam day of the last random suggestion.
    pub last_appearance_on: Option<NaiveDate>,
    /// Gift keys already shown for this occasion, oldest first, at most
    /// `MAX_SHOWN`.
    pub shown_keys: Vec<GiftKey>,
    /// The gift being shown, chosen by "Chốt món này" (P59).
    pub current_key: Option<GiftKey>,
}

impl OccasionState {
    /// The state of an occasion with no stored row: nothing shown, nothing
    /// answered.
    pub fn new(key: OccasionKey) -> Self {
        Self {
            key,
            budget_vnd: None,
            early_shown: false,
            late_shown: false,
            dismissed: false,
            answer: None,
            next_window: 0,
            last_appearance_on: None,
            shown_keys: Vec::new(),
            current_key: None,
        }
    }

    /// The reminder state of a calendar occasion (P50): prepared when the
    /// user sees a plan on the day (`has_plan_on_day`, worked out by the
    /// caller) or set a gift budget.
    pub fn reminder_state(&self, has_plan_on_day: bool) -> ReminderState {
        ReminderState {
            prepared: has_plan_on_day || self.budget_vnd.is_some(),
            dismissed: self.dismissed,
            early_shown: self.early_shown,
            late_shown: self.late_shown,
        }
    }

    /// The random-suggestion state of a plan occasion (P51): resolved once
    /// the answer ends suggestions.
    pub fn appearance_state(&self) -> AppearanceState {
        AppearanceState {
            next_window: self.next_window,
            last_on: self.last_appearance_on,
            resolved: self.answer.is_some_and(GiftAnswer::ends_suggestions),
        }
    }
}

/// Written by hand: the key holds a date or a plan id, and the budget and
/// gift keys are private, so only flags and counters are printed.
impl fmt::Debug for OccasionState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OccasionState")
            .field("kind", &self.key.kind().name())
            .field("has_budget", &self.budget_vnd.is_some())
            .field("early_shown", &self.early_shown)
            .field("late_shown", &self.late_shown)
            .field("dismissed", &self.dismissed)
            .field("answer", &self.answer.map(GiftAnswer::as_str))
            .field("next_window", &self.next_window)
            .field("appeared_before", &self.last_appearance_on.is_some())
            .field("shown", &self.shown_keys.len())
            .field("has_current", &self.current_key.is_some())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;

    fn date(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
    }

    fn birthday() -> OccasionState {
        OccasionState::new(OccasionKey::birthday(date(2027, 5, 3)))
    }

    #[test]
    fn new_state_has_nothing_shown_or_answered() {
        let state = birthday();
        assert_eq!(state.reminder_state(false), ReminderState::default());
        assert_eq!(state.appearance_state(), AppearanceState::default());
    }

    #[test]
    fn prepared_by_a_plan_on_the_day_or_a_budget() {
        let mut state = birthday();
        assert!(!state.reminder_state(false).prepared);
        assert!(state.reminder_state(true).prepared);
        state.budget_vnd = Some(0);
        assert!(state.reminder_state(false).prepared, "a zero budget counts");
    }

    #[test]
    fn reminder_state_copies_the_flags() {
        let mut state = birthday();
        state.early_shown = true;
        state.dismissed = true;
        assert_eq!(
            state.reminder_state(false),
            ReminderState {
                prepared: false,
                dismissed: true,
                early_shown: true,
                late_shown: false,
            }
        );
        state.late_shown = true;
        assert!(state.reminder_state(false).late_shown);
    }

    #[test]
    fn appearance_state_is_resolved_by_an_ending_answer() {
        let mut state = OccasionState::new(OccasionKey::plan(Uuid::from_u128(7)));
        state.next_window = 2;
        state.last_appearance_on = Some(date(2027, 1, 2));
        assert_eq!(
            state.appearance_state(),
            AppearanceState {
                next_window: 2,
                last_on: Some(date(2027, 1, 2)),
                resolved: false,
            }
        );
        state.answer = Some(GiftAnswer::Ready);
        assert!(!state.appearance_state().resolved);
        for answer in [GiftAnswer::Chosen, GiftAnswer::OwnGift, GiftAnswer::NoGift] {
            state.answer = Some(answer);
            assert!(state.appearance_state().resolved, "{answer}");
        }
    }

    #[test]
    fn debug_prints_no_date_plan_id_budget_or_gift_key() {
        let mut state = birthday();
        state.budget_vnd = Some(345_678);
        state.answer = Some(GiftAnswer::Chosen);
        state.last_appearance_on = Some(date(2027, 4, 30));
        state.shown_keys = vec![GiftKey::of_type("Nến thơm")];
        state.current_key = Some(GiftKey::of_type("Nến thơm"));
        let mut plan = OccasionState::new(OccasionKey::plan(Uuid::from_u128(
            0x0193_a3f4_7b2c_7d4e_8f10_1234_5678_9abc,
        )));
        plan.current_key = Some(GiftKey::Idea(Uuid::from_u128(
            0x0193_0000_0000_7000_8000_0000_dead_beef,
        )));

        for shown in [
            format!("{state:?}"),
            format!("{state:#?}"),
            format!("{plan:?}"),
        ] {
            for secret in [
                "2027", "05", "345", "Nến", "thơm", "0193", "a3f4", "dead", "beef",
            ] {
                assert!(!shown.contains(secret), "{secret} in {shown}");
            }
        }
        assert_eq!(
            format!("{state:?}"),
            "OccasionState { kind: \"birthday\", has_budget: true, early_shown: false, \
             late_shown: false, dismissed: false, answer: Some(\"chosen\"), next_window: 0, \
             appeared_before: true, shown: 1, has_current: true, .. }"
        );
    }
}
