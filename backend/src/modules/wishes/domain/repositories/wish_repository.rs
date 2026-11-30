use std::future::Future;

use uuid::Uuid;

use crate::modules::wishes::domain::{Wish, WishBody};

/// Most wishes one owner may keep (P21).
pub const MAX_WISHES_PER_OWNER: i64 = 100;

#[derive(Debug, thiserror::Error)]
pub enum WishRepoError {
    /// Any storage failure. The source is kept for logs, never sent to clients.
    #[error("wish storage error")]
    Database(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Storage of wishes. Every function takes the owner's id and only ever
/// reads or changes that owner's rows (P23): there is no lookup by wish id
/// alone.
pub trait WishRepository: Send + Sync + 'static {
    /// The owner's wishes, oldest first.
    fn list(&self, owner_id: Uuid)
    -> impl Future<Output = Result<Vec<Wish>, WishRepoError>> + Send;

    fn count(&self, owner_id: Uuid) -> impl Future<Output = Result<i64, WishRepoError>> + Send;

    fn create(
        &self,
        owner_id: Uuid,
        body: &WishBody,
    ) -> impl Future<Output = Result<Wish, WishRepoError>> + Send;

    /// `None` when the owner has no wish with this id.
    fn update(
        &self,
        owner_id: Uuid,
        id: Uuid,
        body: &WishBody,
    ) -> impl Future<Output = Result<Option<Wish>, WishRepoError>> + Send;

    /// `false` when the owner has no wish with this id.
    fn delete(
        &self,
        owner_id: Uuid,
        id: Uuid,
    ) -> impl Future<Output = Result<bool, WishRepoError>> + Send;
}
