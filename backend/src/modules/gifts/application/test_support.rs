//! Hand-written in-memory fakes of `GiftIdeaRepository` and
//! `GiftOccasionRepository` for the use-case unit tests. They record every
//! call, so tests can prove what reached storage.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

use crate::modules::gifts::domain::{
    GiftAnswer, GiftIdea, GiftIdeaFields, GiftIdeaRepoError, GiftIdeaRepository, GiftKey,
    GiftOccasionRepoError, GiftOccasionRepository, MAX_SHOWN, OccasionKey, OccasionKind,
    OccasionState, ReminderStage,
};
use crate::shared::pagination::Page;

#[derive(Default)]
pub struct FakeGiftIdeas {
    ideas: Mutex<Vec<GiftIdea>>,
    calls: Mutex<Vec<&'static str>>,
}

impl FakeGiftIdeas {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Every repository method called so far, in order.
    pub fn calls(&self) -> Vec<&'static str> {
        self.calls.lock().expect("calls mutex").clone()
    }

    /// Adds an idea directly, bypassing the use cases.
    pub fn insert(&self, idea: GiftIdea) {
        self.ideas.lock().expect("ideas mutex").push(idea);
    }

    fn record(&self, call: &'static str) {
        self.calls.lock().expect("calls mutex").push(call);
    }

    fn all(&self) -> Vec<GiftIdea> {
        self.ideas.lock().expect("ideas mutex").clone()
    }
}

impl GiftIdeaRepository for Arc<FakeGiftIdeas> {
    async fn list_admin(
        &self,
        search: Option<&str>,
        hidden: Option<bool>,
        page: Page,
    ) -> Result<(Vec<GiftIdea>, i64), GiftIdeaRepoError> {
        self.record("list_admin");
        let mut matching: Vec<GiftIdea> = self
            .all()
            .into_iter()
            .filter(|idea| hidden.is_none_or(|hidden| idea.hidden == hidden))
            .filter(|idea| search.is_none_or(|key| idea.fields.search_text().contains(key)))
            .collect();
        matching.sort_by(|a, b| a.fields.name.cmp(&b.fields.name).then(a.id.cmp(&b.id)));
        let total = i64::try_from(matching.len()).expect("fits");
        let offset = usize::try_from(page.offset()).expect("fits");
        let limit = usize::try_from(page.limit()).expect("fits");
        let items = matching.into_iter().skip(offset).take(limit).collect();
        Ok((items, total))
    }

    async fn get(&self, id: Uuid) -> Result<Option<GiftIdea>, GiftIdeaRepoError> {
        self.record("get");
        Ok(self.all().into_iter().find(|idea| idea.id == id))
    }

    async fn create(&self, fields: &GiftIdeaFields) -> Result<GiftIdea, GiftIdeaRepoError> {
        self.record("create");
        let mut ideas = self.ideas.lock().expect("ideas mutex");
        let idea = GiftIdea {
            id: Uuid::from_u128(ideas.len() as u128 + 1),
            fields: fields.clone(),
            hidden: false,
        };
        ideas.push(idea.clone());
        Ok(idea)
    }

    async fn update(
        &self,
        id: Uuid,
        fields: &GiftIdeaFields,
    ) -> Result<GiftIdea, GiftIdeaRepoError> {
        self.record("update");
        let mut ideas = self.ideas.lock().expect("ideas mutex");
        let idea = ideas
            .iter_mut()
            .find(|idea| idea.id == id)
            .ok_or(GiftIdeaRepoError::NotFound)?;
        idea.fields = fields.clone();
        Ok(idea.clone())
    }

    async fn set_hidden(&self, id: Uuid, hidden: bool) -> Result<GiftIdea, GiftIdeaRepoError> {
        self.record("set_hidden");
        let mut ideas = self.ideas.lock().expect("ideas mutex");
        let idea = ideas
            .iter_mut()
            .find(|idea| idea.id == id)
            .ok_or(GiftIdeaRepoError::NotFound)?;
        idea.hidden = hidden;
        Ok(idea.clone())
    }

    async fn visible(&self) -> Result<Vec<GiftIdea>, GiftIdeaRepoError> {
        self.record("visible");
        Ok(self.all().into_iter().filter(|idea| !idea.hidden).collect())
    }
}

/// One write that reached `FakeGiftOccasions`: the method, the user and the
/// couple the caller expected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OccasionWrite {
    pub method: &'static str,
    pub user_id: Uuid,
    pub couple_id: Option<Uuid>,
    pub key: OccasionKey,
}

/// `(giver, couple, gift key, occasion key)` of a chosen gift.
type HistoryRow = (Uuid, Option<Uuid>, GiftKey, OccasionKey);

/// Hand-written in-memory fake of `GiftOccasionRepository`: states keyed by
/// user and occasion key, the chosen history, and a log of every write. A
/// test can script `CoupleChanged` answers for the next writes.
#[derive(Default)]
pub struct FakeGiftOccasions {
    states: Mutex<HashMap<(Uuid, OccasionKey), OccasionState>>,
    history: Mutex<Vec<HistoryRow>>,
    writes: Mutex<Vec<OccasionWrite>>,
    couple_changes: Mutex<usize>,
    /// Keys whose next `mark_reminder` / `record_appearance` finds that
    /// another tab stored it first: the state changes as that tab's write
    /// would, and the call answers `false`.
    taken: Mutex<Vec<OccasionKey>>,
}

impl FakeGiftOccasions {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// The next `n` writes answer `CoupleChanged` and write nothing.
    pub fn fail_couple_check(&self, n: usize) {
        *self.couple_changes.lock().expect("couple mutex") = n;
    }

    /// The next reminder mark or appearance of `key` was stored first by
    /// another tab (Review Focus 5).
    pub fn taken_by_another_tab(&self, key: OccasionKey) {
        self.taken.lock().expect("taken mutex").push(key);
    }

    /// Whether `key`'s next reminder mark or appearance is taken; consumes
    /// the flag.
    fn take(&self, key: &OccasionKey) -> bool {
        let mut taken = self.taken.lock().expect("taken mutex");
        match taken.iter().position(|k| k == key) {
            Some(i) => {
                taken.remove(i);
                true
            }
            None => false,
        }
    }

    pub fn writes(&self) -> Vec<OccasionWrite> {
        self.writes.lock().expect("writes mutex").clone()
    }

    pub fn stored(&self, user_id: Uuid, key: OccasionKey) -> Option<OccasionState> {
        self.states
            .lock()
            .expect("states mutex")
            .get(&(user_id, key))
            .cloned()
    }

    /// Logs the write, then answers `CoupleChanged` if one is scripted.
    fn write(
        &self,
        method: &'static str,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
    ) -> Result<(), GiftOccasionRepoError> {
        self.writes
            .lock()
            .expect("writes mutex")
            .push(OccasionWrite {
                method,
                user_id,
                couple_id,
                key: *key,
            });
        let mut left = self.couple_changes.lock().expect("couple mutex");
        if *left > 0 {
            *left -= 1;
            Err(GiftOccasionRepoError::CoupleChanged)
        } else {
            Ok(())
        }
    }

    fn update(&self, user_id: Uuid, key: &OccasionKey, change: impl FnOnce(&mut OccasionState)) {
        let mut states = self.states.lock().expect("states mutex");
        let state = states
            .entry((user_id, *key))
            .or_insert_with(|| OccasionState::new(*key));
        change(state);
    }
}

impl GiftOccasionRepository for Arc<FakeGiftOccasions> {
    async fn state(
        &self,
        user_id: Uuid,
        keys: &[OccasionKey],
    ) -> Result<Vec<OccasionState>, GiftOccasionRepoError> {
        let states = self.states.lock().expect("states mutex");
        Ok(keys
            .iter()
            .filter_map(|key| states.get(&(user_id, *key)).cloned())
            .collect())
    }

    async fn mark_reminder(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        stage: ReminderStage,
        _now: DateTime<Utc>,
    ) -> Result<bool, GiftOccasionRepoError> {
        self.write("mark_reminder", user_id, couple_id, key)?;
        let taken = self.take(key);
        let mut marked = false;
        self.update(user_id, key, |state| {
            let shown = match stage {
                ReminderStage::Early => &mut state.early_shown,
                ReminderStage::Late => &mut state.late_shown,
            };
            marked = !*shown;
            *shown = true;
        });
        Ok(marked && !taken)
    }

    async fn record_appearance(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        window_index: u8,
        today: NaiveDate,
    ) -> Result<bool, GiftOccasionRepoError> {
        self.write("record_appearance", user_id, couple_id, key)?;
        let taken = self.take(key);
        let mut recorded = false;
        self.update(user_id, key, |state| {
            if state.next_window <= window_index
                && state.last_appearance_on.is_none_or(|last| last < today)
                && state.answer.is_none()
            {
                state.next_window = window_index + 1;
                state.last_appearance_on = Some(today);
                recorded = true;
            }
        });
        Ok(recorded && !taken)
    }

    async fn set_budget(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        amount_vnd: Option<i64>,
    ) -> Result<(), GiftOccasionRepoError> {
        if matches!(key.kind(), OccasionKind::Plan(_)) {
            return Err(GiftOccasionRepoError::Database("plan budget".into()));
        }
        self.write("set_budget", user_id, couple_id, key)?;
        self.update(user_id, key, |state| state.budget_vnd = amount_vnd);
        Ok(())
    }

    async fn show(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        gift_key: &GiftKey,
        restart: bool,
    ) -> Result<bool, GiftOccasionRepoError> {
        self.write("show", user_id, couple_id, key)?;
        let mut is_shown = true;
        self.update(user_id, key, |state| {
            if restart {
                state.shown_keys.clear();
            }
            if !state.shown_keys.contains(gift_key) {
                if state.shown_keys.len() >= MAX_SHOWN {
                    is_shown = false;
                    return;
                }
                state.shown_keys.push(gift_key.clone());
            }
            state.current_key = Some(gift_key.clone());
        });
        Ok(is_shown)
    }

    async fn clear_round(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
    ) -> Result<(), GiftOccasionRepoError> {
        self.write("clear_round", user_id, couple_id, key)?;
        self.update(user_id, key, |state| {
            state.shown_keys.clear();
            state.current_key = None;
        });
        Ok(())
    }

    async fn dismiss(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        _now: DateTime<Utc>,
    ) -> Result<(), GiftOccasionRepoError> {
        self.write("dismiss", user_id, couple_id, key)?;
        self.update(user_id, key, |state| state.dismissed = true);
        Ok(())
    }

    async fn answer(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        same_evening: &[OccasionKey],
        answer: GiftAnswer,
        _now: DateTime<Utc>,
    ) -> Result<(), GiftOccasionRepoError> {
        self.write("answer", user_id, couple_id, key)?;
        let current = self.stored(user_id, *key).and_then(|s| s.current_key);
        if answer == GiftAnswer::Ready {
            self.update(user_id, key, |state| {
                state.answer.get_or_insert(GiftAnswer::Ready);
            });
            return Ok(());
        }
        if answer == GiftAnswer::Chosen && current.is_none() {
            return Err(GiftOccasionRepoError::NoCurrent);
        }
        let mut history = self.history.lock().expect("history mutex");
        history.retain(|(giver, couple, _, occasion)| {
            !(*giver == user_id
                && *couple == couple_id
                && (occasion == key || same_evening.contains(occasion)))
        });
        if let (GiftAnswer::Chosen, Some(current)) = (answer, current) {
            history.push((user_id, couple_id, current, *key));
        }
        drop(history);
        self.update(user_id, key, |state| state.answer = Some(answer));
        Ok(())
    }

    async fn chosen_before(
        &self,
        giver_id: Uuid,
        couple_id: Option<Uuid>,
        except: &[OccasionKey],
    ) -> Result<BTreeSet<GiftKey>, GiftOccasionRepoError> {
        Ok(self
            .history
            .lock()
            .expect("history mutex")
            .iter()
            .filter(|(giver, couple, _, occasion)| {
                *giver == giver_id && *couple == couple_id && !except.contains(occasion)
            })
            .map(|(_, _, gift, _)| gift.clone())
            .collect())
    }
}
