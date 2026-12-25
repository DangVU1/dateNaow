//! Storage contract of the keyword dictionary (P19).

use std::future::Future;

use uuid::Uuid;

use crate::modules::text_analysis::domain::enums::keyword_kind::KeywordKind;
use crate::modules::text_analysis::domain::value_objects::keyword::{Keyword, NewKeyword};
use crate::shared::pagination::Page;

#[derive(Debug, thiserror::Error)]
pub enum KeywordRepoError {
    /// Another keyword has the same kind and phrase (`uq_keywords_kind_phrase`).
    #[error("keyword already exists")]
    Exists,
    #[error("keyword not found")]
    NotFound,
    /// Any storage failure. The source is kept for logs, never sent to clients.
    #[error("keyword storage error")]
    Database(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Filter of the admin keyword list (P30).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeywordFilter {
    pub kind: Option<KeywordKind>,
    /// Keeps phrases that start with this text, compared literally (no
    /// wildcards). The caller normalises it like a phrase.
    pub prefix: Option<String>,
}

pub trait KeywordRepository: Send + Sync + 'static {
    /// Every keyword, ordered by `created_at, id`, so the dictionary is built
    /// the same way on every load (the first alias loaded wins a clash).
    fn load_all(&self) -> impl Future<Output = Result<Vec<Keyword>, KeywordRepoError>> + Send;

    /// One page of keywords ordered by phrase, and the total over all pages.
    fn list(
        &self,
        filter: &KeywordFilter,
        page: Page,
    ) -> impl Future<Output = Result<(Vec<Keyword>, i64), KeywordRepoError>> + Send;

    /// Fails with `Exists` on a duplicate kind and phrase. In the same
    /// transaction, removes the phrase from the unrecognised list (P15).
    fn create(
        &self,
        keyword: NewKeyword,
    ) -> impl Future<Output = Result<Keyword, KeywordRepoError>> + Send;

    /// Replaces every field. Fails with `NotFound` or `Exists`. Also removes
    /// the new phrase from the unrecognised list.
    fn update(
        &self,
        id: Uuid,
        keyword: NewKeyword,
    ) -> impl Future<Output = Result<Keyword, KeywordRepoError>> + Send;

    /// Returns `false` when no keyword has this id.
    fn delete(&self, id: Uuid) -> impl Future<Output = Result<bool, KeywordRepoError>> + Send;

    /// Every distinct `gift_name` of the gift keywords, sorted (plan 4
    /// Task 3: the gift types of the gift idea catalogue).
    fn gift_names(&self) -> impl Future<Output = Result<Vec<String>, KeywordRepoError>> + Send;
}
