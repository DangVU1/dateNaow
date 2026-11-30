//! A hand-written fake repository and helpers for the use-case unit tests.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::modules::text_analysis::application::record_unrecognized::{
    RecordUnrecognizedHandler, UserKeySecret,
};
use crate::modules::text_analysis::application::test_support::{FakeKeywords, FakeUnrecognized};
use crate::modules::text_analysis::application::{DictionaryStore, TextAnalysis};
use crate::modules::wishes::domain::{Wish, WishBody, WishRepoError, WishRepository};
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

/// Wishes in memory, filtered by owner like the real one. It logs every call
/// with the owner id it was given.
#[derive(Default)]
pub struct FakeWishes {
    wishes: Mutex<Vec<Wish>>,
    calls: Mutex<Vec<(&'static str, Uuid)>>,
    next_id: AtomicU64,
    fail_writes: AtomicBool,
}

impl FakeWishes {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Adds a wish for `owner_id` directly, without logging a call.
    pub fn seed(&self, owner_id: Uuid, body: &str) -> Wish {
        let n = self.next_id.fetch_add(1, Ordering::SeqCst);
        let at = start() + Duration::seconds(n as i64);
        let wish = Wish {
            id: Uuid::from_u128(0x1000 + u128::from(n)),
            owner_id,
            body: WishBody::parse(body)
                .expect("valid body")
                .as_str()
                .to_owned(),
            created_at: at,
            updated_at: at,
        };
        self.wishes.lock().expect("wishes mutex").push(wish.clone());
        wish
    }

    pub fn wishes(&self) -> Vec<Wish> {
        self.wishes.lock().expect("wishes mutex").clone()
    }

    pub fn calls(&self) -> Vec<(&'static str, Uuid)> {
        self.calls.lock().expect("calls mutex").clone()
    }

    /// Makes `create`, `update` and `delete` fail.
    pub fn fail_writes(&self) {
        self.fail_writes.store(true, Ordering::SeqCst);
    }

    fn log(&self, call: &'static str, owner_id: Uuid) {
        self.calls
            .lock()
            .expect("calls mutex")
            .push((call, owner_id));
    }

    fn check_write(&self) -> Result<(), WishRepoError> {
        if self.fail_writes.load(Ordering::SeqCst) {
            return Err(WishRepoError::Database("disk full".into()));
        }
        Ok(())
    }
}

impl WishRepository for Arc<FakeWishes> {
    async fn list(&self, owner_id: Uuid) -> Result<Vec<Wish>, WishRepoError> {
        self.log("list", owner_id);
        Ok(self
            .wishes()
            .into_iter()
            .filter(|wish| wish.owner_id == owner_id)
            .collect())
    }

    async fn count(&self, owner_id: Uuid) -> Result<i64, WishRepoError> {
        self.log("count", owner_id);
        Ok(self
            .wishes()
            .iter()
            .filter(|wish| wish.owner_id == owner_id)
            .count() as i64)
    }

    async fn create(&self, owner_id: Uuid, body: &WishBody) -> Result<Wish, WishRepoError> {
        self.log("create", owner_id);
        self.check_write()?;
        Ok(self.seed(owner_id, body.as_str()))
    }

    async fn update(
        &self,
        owner_id: Uuid,
        id: Uuid,
        body: &WishBody,
    ) -> Result<Option<Wish>, WishRepoError> {
        self.log("update", owner_id);
        self.check_write()?;
        let mut wishes = self.wishes.lock().expect("wishes mutex");
        Ok(wishes
            .iter_mut()
            .find(|wish| wish.owner_id == owner_id && wish.id == id)
            .map(|wish| {
                wish.body = body.as_str().to_owned();
                wish.updated_at += Duration::minutes(1);
                wish.clone()
            }))
    }

    async fn delete(&self, owner_id: Uuid, id: Uuid) -> Result<bool, WishRepoError> {
        self.log("delete", owner_id);
        self.check_write()?;
        let mut wishes = self.wishes.lock().expect("wishes mutex");
        let before = wishes.len();
        wishes.retain(|wish| !(wish.owner_id == owner_id && wish.id == id));
        Ok(wishes.len() < before)
    }
}
