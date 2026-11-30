//! Storage contract of the unrecognised-phrase list (P15, DECISIONS #20).

use std::fmt;
use std::future::Future;

use uuid::Uuid;

use crate::shared::pagination::Page;

/// Admins see a phrase only once this many different users wrote it (O3).
pub const MIN_DISTINCT_USERS: i64 = 3;
/// A phrase still below `MIN_DISTINCT_USERS` this many days after it was
/// first recorded is deleted (P15).
pub const UNRECOGNIZED_RETENTION_DAYS: i32 = 90;

#[derive(Debug, thiserror::Error)]
pub enum UnrecognizedRepoError {
    /// Any storage failure. The source is kept for logs, never sent to clients.
    #[error("unrecognised phrase storage error")]
    Database(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// One phrase written by one user, as it is stored: the user only as a keyed
/// hash that differs per phrase.
#[derive(Clone, PartialEq, Eq)]
pub struct UnrecognizedRecord {
    pub phrase: String,
    pub user_key: [u8; 32],
}

/// Written by hand so the phrase, which comes from a user's text, is never
/// printed.
impl fmt::Debug for UnrecognizedRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UnrecognizedRecord").finish_non_exhaustive()
    }
}

/// A phrase as admins see it: never a user, only how many users wrote it.
#[derive(Clone, PartialEq, Eq)]
pub struct UnrecognizedEntry {
    pub id: Uuid,
    pub phrase: String,
    pub user_count: i64,
}

/// Written by hand so the phrase, which comes from users' texts, is never
/// printed.
impl fmt::Debug for UnrecognizedEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UnrecognizedEntry")
            .field("id", &self.id)
            .field("user_count", &self.user_count)
            .finish_non_exhaustive()
    }
}

pub trait UnrecognizedRepository: Send + Sync + 'static {
    /// Deletes phrases first recorded more than `UNRECOGNIZED_RETENTION_DAYS`
    /// ago that still have fewer than `MIN_DISTINCT_USERS` users. Run before
    /// every `record`; a failure there must not stop the record.
    fn prune_expired(&self) -> impl Future<Output = Result<(), UnrecognizedRepoError>> + Send;

    /// Stores each phrase once and each (phrase, user key) once, so saving the
    /// same text again does not raise the count. A phrase may repeat.
    fn record(
        &self,
        records: &[UnrecognizedRecord],
    ) -> impl Future<Output = Result<(), UnrecognizedRepoError>> + Send;

    /// One page of the phrases written by at least `MIN_DISTINCT_USERS`
    /// users, most users first, then by phrase; and their total. The
    /// threshold is fixed here so no caller can lower it (O3).
    fn list_visible(
        &self,
        page: Page,
    ) -> impl Future<Output = Result<(Vec<UnrecognizedEntry>, i64), UnrecognizedRepoError>> + Send;

    /// Returns `false` when no phrase has this id.
    fn delete(&self, id: Uuid) -> impl Future<Output = Result<bool, UnrecognizedRepoError>> + Send;
}
