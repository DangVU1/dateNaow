//! The in-memory keyword dictionary (P19).
//!
//! Readers take an `Arc<Dictionary>`. An admin edit calls [`invalidate`],
//! which drops the cached copy and bumps a generation counter; the next
//! reader loads a fresh copy. A load caches its result only if the
//! generation did not change while it ran, so a load that started before an
//! edit can never put the old dictionary back after the edit.
//!
//! `RwLock` is justified here (CLAUDE.md §16): one instance, many readers,
//! rare edits. The lock is never held across an `.await`.
//!
//! [`invalidate`]: DictionaryStore::invalidate

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, PoisonError, RwLock};

use crate::modules::text_analysis::application::TextAnalysisError;
use crate::modules::text_analysis::domain::{Dictionary, KeywordRepository};

pub struct DictionaryStore<R> {
    keywords: R,
    current: RwLock<Option<Arc<Dictionary>>>,
    generation: AtomicU64,
}

impl<R: KeywordRepository> DictionaryStore<R> {
    pub fn new(keywords: R) -> Self {
        Self {
            keywords,
            current: RwLock::new(None),
            generation: AtomicU64::new(0),
        }
    }

    /// The current dictionary, loaded from storage on first use or after
    /// [`invalidate`](Self::invalidate). A failed load is returned and tried
    /// again on the next call.
    pub async fn snapshot(&self) -> Result<Arc<Dictionary>, TextAnalysisError> {
        if let Some(dictionary) = self.cached() {
            return Ok(dictionary);
        }

        let generation = self.generation.load(Ordering::SeqCst);
        let dictionary = Arc::new(Dictionary::new(self.keywords.load_all().await?));

        let mut current = self.current.write().unwrap_or_else(PoisonError::into_inner);
        // Compared under the write lock, which `invalidate` also holds while
        // it bumps the counter, so no edit can slip in between.
        if self.generation.load(Ordering::SeqCst) == generation {
            match current.as_ref() {
                // Another reader cached the same generation first: share it.
                Some(existing) => return Ok(existing.clone()),
                None => *current = Some(dictionary.clone()),
            }
        }
        Ok(dictionary)
    }

    /// Passes `result` through, invalidating the dictionary unless the write
    /// surely did not happen: after a success, and also after an `Internal`
    /// error, because the commit may have succeeded on the server even if
    /// the reply was lost. Validation, permission, not-found and conflict
    /// errors leave the dictionary as it is.
    pub fn invalidate_after<T>(
        &self,
        result: Result<T, TextAnalysisError>,
    ) -> Result<T, TextAnalysisError> {
        if matches!(result, Ok(_) | Err(TextAnalysisError::Internal(_))) {
            self.invalidate();
        }
        result
    }

    /// Drops the cached dictionary; call after every keyword edit.
    pub fn invalidate(&self) {
        let mut current = self.current.write().unwrap_or_else(PoisonError::into_inner);
        *current = None;
        self.generation.fetch_add(1, Ordering::SeqCst);
    }

    /// Loads the dictionary at startup so the first request does not wait.
    /// A failure is only logged: the next `snapshot` tries again.
    pub async fn warm_up(&self) {
        match self.snapshot().await {
            Ok(dictionary) => {
                tracing::info!(entries = dictionary.len(), "keyword dictionary loaded");
            }
            Err(error) => {
                tracing::warn!(error = ?error, "keyword dictionary could not be loaded at startup");
            }
        }
    }

    fn cached(&self) -> Option<Arc<Dictionary>> {
        self.current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::AtomicUsize;

    use tokio::sync::Notify;
    use uuid::Uuid;

    use super::*;
    use crate::modules::text_analysis::domain::{
        Keyword, KeywordFilter, KeywordKind, KeywordRepoError, NewKeyword,
    };
    use crate::shared::pagination::Page;

    /// Serves `entries`; can fail once, or hold a load until released.
    #[derive(Default)]
    struct FakeKeywords {
        entries: Mutex<Vec<Keyword>>,
        loads: AtomicUsize,
        fail_next: Mutex<bool>,
        hold: Mutex<bool>,
        started: Notify,
        release: Notify,
    }

    impl FakeKeywords {
        fn add(&self, phrase: &str) {
            let mut entries = self.entries.lock().expect("entries");
            let id = Uuid::from_u128(entries.len() as u128 + 1);
            let keyword = NewKeyword::validate(KeywordKind::Stopword, phrase, None, &[], None)
                .expect("valid stopword")
                .with_id(id);
            entries.push(keyword);
        }

        fn loads(&self) -> usize {
            self.loads.load(Ordering::SeqCst)
        }
    }

    impl KeywordRepository for Arc<FakeKeywords> {
        async fn load_all(&self) -> Result<Vec<Keyword>, KeywordRepoError> {
            self.loads.fetch_add(1, Ordering::SeqCst);
            // Read the entries first: the held load returns the old copy.
            let entries = self.entries.lock().expect("entries").clone();
            let hold = std::mem::take(&mut *self.hold.lock().expect("hold"));
            if hold {
                self.started.notify_one();
                self.release.notified().await;
            }
            if std::mem::take(&mut *self.fail_next.lock().expect("fail")) {
                return Err(KeywordRepoError::Database("boom".into()));
            }
            Ok(entries)
        }

        async fn list(
            &self,
            _: &KeywordFilter,
            _: Page,
        ) -> Result<(Vec<Keyword>, i64), KeywordRepoError> {
            unimplemented!("not used by DictionaryStore")
        }

        async fn create(&self, _: NewKeyword) -> Result<Keyword, KeywordRepoError> {
            unimplemented!("not used by DictionaryStore")
        }

        async fn update(&self, _: Uuid, _: NewKeyword) -> Result<Keyword, KeywordRepoError> {
            unimplemented!("not used by DictionaryStore")
        }

        async fn delete(&self, _: Uuid) -> Result<bool, KeywordRepoError> {
            unimplemented!("not used by DictionaryStore")
        }

        async fn gift_names(&self) -> Result<Vec<String>, KeywordRepoError> {
            unimplemented!("not used by DictionaryStore")
        }
    }

    fn store() -> (Arc<DictionaryStore<Arc<FakeKeywords>>>, Arc<FakeKeywords>) {
        let fake = Arc::new(FakeKeywords::default());
        (Arc::new(DictionaryStore::new(fake.clone())), fake)
    }

    #[tokio::test]
    async fn snapshot_loads_once_until_invalidated() {
        let (store, fake) = store();
        fake.add("mình");

        let first = store.snapshot().await.expect("load");
        let second = store.snapshot().await.expect("cached");
        assert_eq!(fake.loads(), 1);
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(first.len(), 1);

        fake.add("tôi");
        assert_eq!(store.snapshot().await.expect("cached").len(), 1);

        store.invalidate();
        let third = store.snapshot().await.expect("reload");
        assert_eq!(fake.loads(), 2);
        assert_eq!(third.len(), 2);
    }

    #[tokio::test]
    async fn load_failure_is_returned_and_retried_next_time() {
        let (store, fake) = store();
        fake.add("mình");
        *fake.fail_next.lock().expect("fail") = true;

        let error = store.snapshot().await.expect_err("load fails");
        assert!(matches!(error, TextAnalysisError::Internal(_)));

        let dictionary = store.snapshot().await.expect("retried");
        assert_eq!(dictionary.len(), 1);
        assert_eq!(fake.loads(), 2);
    }

    #[tokio::test]
    async fn invalidate_during_load_is_not_lost() {
        let (store, fake) = store();
        fake.add("mình");
        *fake.hold.lock().expect("hold") = true;

        let loading = tokio::spawn({
            let store = store.clone();
            async move { store.snapshot().await }
        });
        fake.started.notified().await;
        // An admin edit lands while the old copy is being loaded.
        fake.add("tôi");
        store.invalidate();
        fake.release.notify_one();

        let stale = loading.await.expect("task").expect("load");
        assert_eq!(
            stale.len(),
            1,
            "the reader that started early gets its copy"
        );

        let fresh = store.snapshot().await.expect("reload");
        assert_eq!(fake.loads(), 2, "the stale copy was not cached");
        assert_eq!(fresh.len(), 2);
    }

    #[tokio::test]
    async fn warm_up_loads_and_tolerates_failure() {
        let (store, fake) = store();
        *fake.fail_next.lock().expect("fail") = true;
        store.warm_up().await;
        assert_eq!(fake.loads(), 1);

        store.warm_up().await;
        store.snapshot().await.expect("cached");
        assert_eq!(fake.loads(), 2);
    }
}
