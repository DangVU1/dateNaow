//! A hand-written fake repository and helpers for the use-case unit tests.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::modules::partner_notes::domain::{
    NoteBody, PartnerBirthday, PartnerNote, PartnerNoteRepoError, PartnerNoteRepository,
};
use crate::modules::text_analysis::application::record_unrecognized::{
    RecordUnrecognizedHandler, UserKeySecret,
};
use crate::modules::text_analysis::application::test_support::{FakeKeywords, FakeUnrecognized};
use crate::modules::text_analysis::application::{DictionaryStore, TextAnalysis};
use crate::shared::actor::{Actor, Role};

pub const OWNER: Uuid = Uuid::from_u128(0x0A);
pub const PARTNER: Uuid = Uuid::from_u128(0x0B);
pub const STRANGER: Uuid = Uuid::from_u128(0x0C);
pub const ADMIN: Uuid = Uuid::from_u128(0x0D);

pub fn user(id: Uuid) -> Actor {
    Actor {
        user_id: id,
        role: Role::User,
    }
}

pub fn admin() -> Actor {
    Actor {
        user_id: ADMIN,
        role: Role::Admin,
    }
}

pub type FakeAnalysis = TextAnalysis<Arc<FakeKeywords>, Arc<FakeUnrecognized>>;

/// The real `TextAnalysis` on fake repositories.
pub fn analysis(keywords: Arc<FakeKeywords>, phrases: Arc<FakeUnrecognized>) -> FakeAnalysis {
    let dictionary = Arc::new(DictionaryStore::new(keywords));
    let recorder = Arc::new(RecordUnrecognizedHandler::new(
        dictionary.clone(),
        phrases,
        UserKeySecret::new(b"test-keyword-user-secret-at-least-32-bytes"),
    ));
    TextAnalysis::new(dictionary, recorder)
}

fn start() -> DateTime<Utc> {
    "2026-11-25T09:00:00Z".parse().expect("valid timestamp")
}

/// Notes and birthdays in memory, filtered by author like the real one. It
/// logs every call with the author id it was given.
#[derive(Default)]
pub struct FakeNotes {
    notes: Mutex<Vec<PartnerNote>>,
    birthdays: Mutex<HashMap<Uuid, PartnerBirthday>>,
    calls: Mutex<Vec<(&'static str, Uuid)>>,
    next_id: AtomicU64,
    fail_writes: AtomicBool,
}

impl FakeNotes {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Adds a note for `author_id` directly, without logging a call.
    pub fn seed(&self, author_id: Uuid, body: &str) -> PartnerNote {
        let n = self.next_id.fetch_add(1, Ordering::SeqCst);
        let at = start() + Duration::seconds(n as i64);
        let note = PartnerNote {
            id: Uuid::from_u128(0x1000 + u128::from(n)),
            author_id,
            body: NoteBody::parse(body)
                .expect("valid body")
                .as_str()
                .to_owned(),
            created_at: at,
            updated_at: at,
        };
        self.notes.lock().expect("notes mutex").push(note.clone());
        note
    }

    pub fn notes(&self) -> Vec<PartnerNote> {
        self.notes.lock().expect("notes mutex").clone()
    }

    pub fn birthday_of(&self, author_id: Uuid) -> Option<PartnerBirthday> {
        self.birthdays
            .lock()
            .expect("birthdays mutex")
            .get(&author_id)
            .copied()
    }

    pub fn calls(&self) -> Vec<(&'static str, Uuid)> {
        self.calls.lock().expect("calls mutex").clone()
    }

    /// Makes `create`, `update` and `delete` fail.
    pub fn fail_writes(&self) {
        self.fail_writes.store(true, Ordering::SeqCst);
    }

    fn log(&self, call: &'static str, author_id: Uuid) {
        self.calls
            .lock()
            .expect("calls mutex")
            .push((call, author_id));
    }

    fn check_write(&self) -> Result<(), PartnerNoteRepoError> {
        if self.fail_writes.load(Ordering::SeqCst) {
            return Err(PartnerNoteRepoError::Database("disk full".into()));
        }
        Ok(())
    }
}

impl PartnerNoteRepository for Arc<FakeNotes> {
    async fn list(&self, author_id: Uuid) -> Result<Vec<PartnerNote>, PartnerNoteRepoError> {
        self.log("list", author_id);
        Ok(self
            .notes()
            .into_iter()
            .filter(|note| note.author_id == author_id)
            .collect())
    }

    async fn count(&self, author_id: Uuid) -> Result<i64, PartnerNoteRepoError> {
        self.log("count", author_id);
        Ok(self
            .notes()
            .iter()
            .filter(|note| note.author_id == author_id)
            .count() as i64)
    }

    async fn create(
        &self,
        author_id: Uuid,
        body: &NoteBody,
    ) -> Result<PartnerNote, PartnerNoteRepoError> {
        self.log("create", author_id);
        self.check_write()?;
        Ok(self.seed(author_id, body.as_str()))
    }

    async fn update(
        &self,
        author_id: Uuid,
        id: Uuid,
        body: &NoteBody,
    ) -> Result<Option<PartnerNote>, PartnerNoteRepoError> {
        self.log("update", author_id);
        self.check_write()?;
        let mut notes = self.notes.lock().expect("notes mutex");
        Ok(notes
            .iter_mut()
            .find(|note| note.author_id == author_id && note.id == id)
            .map(|note| {
                note.body = body.as_str().to_owned();
                note.updated_at += Duration::minutes(1);
                note.clone()
            }))
    }

    async fn delete(&self, author_id: Uuid, id: Uuid) -> Result<bool, PartnerNoteRepoError> {
        self.log("delete", author_id);
        self.check_write()?;
        let mut notes = self.notes.lock().expect("notes mutex");
        let before = notes.len();
        notes.retain(|note| !(note.author_id == author_id && note.id == id));
        Ok(notes.len() < before)
    }

    async fn get_birthday(
        &self,
        author_id: Uuid,
    ) -> Result<Option<PartnerBirthday>, PartnerNoteRepoError> {
        self.log("get_birthday", author_id);
        Ok(self.birthday_of(author_id))
    }

    async fn set_birthday(
        &self,
        author_id: Uuid,
        birthday: PartnerBirthday,
    ) -> Result<(), PartnerNoteRepoError> {
        self.log("set_birthday", author_id);
        self.birthdays
            .lock()
            .expect("birthdays mutex")
            .insert(author_id, birthday);
        Ok(())
    }

    async fn clear_birthday(&self, author_id: Uuid) -> Result<(), PartnerNoteRepoError> {
        self.log("clear_birthday", author_id);
        self.birthdays
            .lock()
            .expect("birthdays mutex")
            .remove(&author_id);
        Ok(())
    }
}
