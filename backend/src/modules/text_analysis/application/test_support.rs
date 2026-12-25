//! Hand-written fake repositories shared by the use-case unit tests, also
//! by those of the modules that call `TextAnalysis`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use uuid::Uuid;

use crate::modules::text_analysis::domain::{
    Keyword, KeywordFilter, KeywordKind, KeywordRepoError, KeywordRepository, NewKeyword,
    UnrecognizedEntry, UnrecognizedRecord, UnrecognizedRepoError, UnrecognizedRepository,
};
use crate::shared::pagination::Page;

/// A fixed dictionary: gift `son`, stopwords `muốn` and `mình`, negation `không`.
pub struct FakeKeywords(Vec<Keyword>);

impl FakeKeywords {
    pub fn small() -> Arc<Self> {
        let entries = [
            NewKeyword::validate(KeywordKind::Gift, "son", Some("Son"), &[], None),
            NewKeyword::validate(KeywordKind::Stopword, "muốn", None, &[], None),
            NewKeyword::validate(KeywordKind::Stopword, "mình", None, &[], None),
            NewKeyword::validate(KeywordKind::Negation, "không", None, &[], None),
        ];
        Self::with_entries(
            entries
                .into_iter()
                .map(|k| k.expect("valid keyword"))
                .collect(),
        )
    }

    /// A dictionary of exactly `entries`, with ids 1, 2, 3...
    pub fn with_entries(entries: Vec<NewKeyword>) -> Arc<Self> {
        Arc::new(Self(
            entries
                .into_iter()
                .enumerate()
                .map(|(i, k)| k.with_id(Uuid::from_u128(i as u128 + 1)))
                .collect(),
        ))
    }
}

impl KeywordRepository for Arc<FakeKeywords> {
    async fn load_all(&self) -> Result<Vec<Keyword>, KeywordRepoError> {
        Ok(self.0.clone())
    }

    async fn list(
        &self,
        _: &KeywordFilter,
        _: Page,
    ) -> Result<(Vec<Keyword>, i64), KeywordRepoError> {
        unimplemented!("not used")
    }

    async fn create(&self, _: NewKeyword) -> Result<Keyword, KeywordRepoError> {
        unimplemented!("not used")
    }

    async fn update(&self, _: Uuid, _: NewKeyword) -> Result<Keyword, KeywordRepoError> {
        unimplemented!("not used")
    }

    async fn delete(&self, _: Uuid) -> Result<bool, KeywordRepoError> {
        unimplemented!("not used")
    }

    /// Distinct gift names of the gift keywords, sorted by byte order.
    async fn gift_names(&self) -> Result<Vec<String>, KeywordRepoError> {
        let mut names: Vec<String> = self
            .0
            .iter()
            .filter(|k| k.kind == KeywordKind::Gift)
            .filter_map(|k| k.gift_name.clone())
            .collect();
        names.sort();
        names.dedup();
        Ok(names)
    }
}

/// Keeps every `record` call; can be made to fail.
#[derive(Default)]
pub struct FakeUnrecognized {
    calls: Mutex<Vec<Vec<UnrecognizedRecord>>>,
    prunes: Mutex<usize>,
    fail: AtomicBool,
    fail_prune: AtomicBool,
}

impl FakeUnrecognized {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn calls(&self) -> Vec<Vec<UnrecognizedRecord>> {
        self.calls.lock().expect("calls mutex").clone()
    }

    pub fn fail(&self) {
        self.fail.store(true, Ordering::SeqCst);
    }

    pub fn fail_prune(&self) {
        self.fail_prune.store(true, Ordering::SeqCst);
    }

    pub fn prunes(&self) -> usize {
        *self.prunes.lock().expect("prunes mutex")
    }
}

impl UnrecognizedRepository for Arc<FakeUnrecognized> {
    async fn prune_expired(&self) -> Result<(), UnrecognizedRepoError> {
        *self.prunes.lock().expect("prunes mutex") += 1;
        if self.fail_prune.load(Ordering::SeqCst) {
            return Err(UnrecognizedRepoError::Database("prune timed out".into()));
        }
        Ok(())
    }

    async fn record(&self, records: &[UnrecognizedRecord]) -> Result<(), UnrecognizedRepoError> {
        self.calls
            .lock()
            .expect("calls mutex")
            .push(records.to_vec());
        if self.fail.load(Ordering::SeqCst) {
            return Err(UnrecognizedRepoError::Database("connection refused".into()));
        }
        Ok(())
    }

    async fn list_visible(
        &self,
        _: Page,
    ) -> Result<(Vec<UnrecognizedEntry>, i64), UnrecognizedRepoError> {
        unimplemented!("not used")
    }

    async fn delete(&self, _: Uuid) -> Result<bool, UnrecognizedRepoError> {
        unimplemented!("not used")
    }
}

/// Records which keyword methods were called. `list` returns no rows,
/// `create`/`update` return the keyword they were given (id 1), `delete`
/// returns `delete_result`. `next_error` makes the next write fail.
#[derive(Default)]
pub struct RecordingKeywords {
    calls: Mutex<Vec<&'static str>>,
    filters: Mutex<Vec<(KeywordFilter, Page)>>,
    next_error: Mutex<Option<KeywordRepoError>>,
    delete_result: AtomicBool,
}

impl RecordingKeywords {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn calls(&self) -> Vec<&'static str> {
        self.calls.lock().expect("calls mutex").clone()
    }

    /// Every `list` call's filter and page.
    pub fn filters(&self) -> Vec<(KeywordFilter, Page)> {
        self.filters.lock().expect("filters mutex").clone()
    }

    pub fn fail_next(&self, error: KeywordRepoError) {
        *self.next_error.lock().expect("error mutex") = Some(error);
    }

    pub fn delete_finds(&self, found: bool) {
        self.delete_result.store(found, Ordering::SeqCst);
    }

    fn call(&self, name: &'static str) -> Result<(), KeywordRepoError> {
        self.calls.lock().expect("calls mutex").push(name);
        match self.next_error.lock().expect("error mutex").take() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

impl KeywordRepository for Arc<RecordingKeywords> {
    async fn load_all(&self) -> Result<Vec<Keyword>, KeywordRepoError> {
        self.calls.lock().expect("calls mutex").push("load_all");
        Ok(Vec::new())
    }

    async fn list(
        &self,
        filter: &KeywordFilter,
        page: Page,
    ) -> Result<(Vec<Keyword>, i64), KeywordRepoError> {
        self.call("list")?;
        self.filters
            .lock()
            .expect("filters mutex")
            .push((filter.clone(), page));
        Ok((Vec::new(), 0))
    }

    async fn create(&self, keyword: NewKeyword) -> Result<Keyword, KeywordRepoError> {
        self.call("create")?;
        Ok(keyword.with_id(Uuid::from_u128(1)))
    }

    async fn update(&self, id: Uuid, keyword: NewKeyword) -> Result<Keyword, KeywordRepoError> {
        self.call("update")?;
        Ok(keyword.with_id(id))
    }

    async fn delete(&self, _: Uuid) -> Result<bool, KeywordRepoError> {
        self.call("delete")?;
        Ok(self.delete_result.load(Ordering::SeqCst))
    }

    async fn gift_names(&self) -> Result<Vec<String>, KeywordRepoError> {
        self.call("gift_names")?;
        Ok(Vec::new())
    }
}

/// Records which unrecognised-phrase methods were called. `list_visible`
/// returns no rows, `delete` returns `delete_result`.
#[derive(Default)]
pub struct RecordingUnrecognized {
    calls: Mutex<Vec<&'static str>>,
    delete_result: AtomicBool,
}

impl RecordingUnrecognized {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn calls(&self) -> Vec<&'static str> {
        self.calls.lock().expect("calls mutex").clone()
    }

    pub fn delete_finds(&self, found: bool) {
        self.delete_result.store(found, Ordering::SeqCst);
    }

    fn call(&self, name: &'static str) {
        self.calls.lock().expect("calls mutex").push(name);
    }
}

impl UnrecognizedRepository for Arc<RecordingUnrecognized> {
    async fn prune_expired(&self) -> Result<(), UnrecognizedRepoError> {
        self.call("prune_expired");
        Ok(())
    }

    async fn record(&self, _: &[UnrecognizedRecord]) -> Result<(), UnrecognizedRepoError> {
        self.call("record");
        Ok(())
    }

    async fn list_visible(
        &self,
        _: Page,
    ) -> Result<(Vec<UnrecognizedEntry>, i64), UnrecognizedRepoError> {
        self.call("list_visible");
        Ok((Vec::new(), 0))
    }

    async fn delete(&self, _: Uuid) -> Result<bool, UnrecognizedRepoError> {
        self.call("delete");
        Ok(self.delete_result.load(Ordering::SeqCst))
    }
}
