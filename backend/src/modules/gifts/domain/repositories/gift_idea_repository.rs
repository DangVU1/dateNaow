//! Storage contract of the gift idea catalogue (P56, plan 4 Task 3).

use std::future::Future;

use uuid::Uuid;

use crate::modules::gifts::domain::entities::gift_idea::GiftIdea;
use crate::modules::gifts::domain::value_objects::gift_idea_fields::GiftIdeaFields;
use crate::shared::pagination::Page;

#[derive(Debug, thiserror::Error)]
pub enum GiftIdeaRepoError {
    #[error("gift idea not found")]
    NotFound,
    /// Any storage failure, or a stored row the domain rules reject. The
    /// source is kept for logs, never sent to clients; it never holds the
    /// row's texts or prices.
    #[error("gift idea storage error")]
    Database(#[source] Box<dyn std::error::Error + Send + Sync>),
}

pub trait GiftIdeaRepository: Send + Sync + 'static {
    /// One page of ideas ordered by name, then id, and the total over all
    /// pages. `search`: keeps ideas whose stored search text contains this
    /// key, compared literally (no wildcards); the caller builds it with
    /// [`search_key`]. `hidden`: `Some(true)` only hidden ideas,
    /// `Some(false)` only visible ones, `None` both.
    ///
    /// [`search_key`]: crate::modules::gifts::domain::search_key
    fn list_admin(
        &self,
        search: Option<&str>,
        hidden: Option<bool>,
        page: Page,
    ) -> impl Future<Output = Result<(Vec<GiftIdea>, i64), GiftIdeaRepoError>> + Send;

    /// Any idea, hidden or not.
    fn get(
        &self,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<GiftIdea>, GiftIdeaRepoError>> + Send;

    /// Stores a new visible idea with its search text.
    fn create(
        &self,
        fields: &GiftIdeaFields,
    ) -> impl Future<Output = Result<GiftIdea, GiftIdeaRepoError>> + Send;

    /// Replaces every field and the search text, and bumps `updated_at`.
    /// Keeps the hidden state. Fails with `NotFound`.
    fn update(
        &self,
        id: Uuid,
        fields: &GiftIdeaFields,
    ) -> impl Future<Output = Result<GiftIdea, GiftIdeaRepoError>> + Send;

    /// Hides or shows an idea. Idempotent: hiding a hidden idea keeps its
    /// first hiding time, and `updated_at` moves only on a real change.
    /// Fails with `NotFound`.
    fn set_hidden(
        &self,
        id: Uuid,
        hidden: bool,
    ) -> impl Future<Output = Result<GiftIdea, GiftIdeaRepoError>> + Send;

    /// Every visible idea, for gift selection, in one query, ordered by
    /// name, then id.
    fn visible(&self) -> impl Future<Output = Result<Vec<GiftIdea>, GiftIdeaRepoError>> + Send;
}
