//! Storage contract of the place catalogue (P39, P40).

use std::fmt;
use std::future::Future;

use uuid::Uuid;

use crate::modules::places::domain::entities::place::Place;
use crate::modules::places::domain::value_objects::place_fields::PlaceFields;
use crate::shared::pagination::Page;

#[derive(Debug, thiserror::Error)]
pub enum PlaceRepoError {
    #[error("place not found")]
    NotFound,
    /// Any storage failure. The source is kept for logs, never sent to clients.
    #[error("place storage error")]
    Database(#[source] Box<dyn std::error::Error + Send + Sync>),
    /// The write may or may not have been saved (for example, the commit's
    /// reply was lost). Callers must not undo side effects that the saved
    /// state could depend on.
    #[error("place storage outcome unknown")]
    Unconfirmed(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Filter of the place lists. Every field `None` means "no filter".
#[derive(Clone, Default, PartialEq, Eq)]
pub struct PlaceFilter {
    /// Keeps places whose search text contains this key, compared literally
    /// (no wildcards). The caller builds it with [`search_key`].
    ///
    /// [`search_key`]: crate::modules::places::domain::search_key
    pub search: Option<String>,
    /// Exact district (the API name of `PlaceFields::area`).
    pub district: Option<String>,
    /// `Some(false)`: only visible places; `Some(true)`: only hidden ones.
    pub hidden: Option<bool>,
}

/// Written by hand: only which filters are set, never the search text or the
/// district (P43: no query string in logs).
impl fmt::Debug for PlaceFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlaceFilter")
            .field("search", &self.search.is_some())
            .field("district", &self.district.is_some())
            .field("hidden", &self.hidden)
            .finish()
    }
}

/// Every method that returns places loads their opening hours too, in one
/// extra query for all of them (no N+1).
pub trait PlaceRepository: Send + Sync + 'static {
    /// One page of places ordered by name, then id, and the total over all
    /// pages.
    fn list(
        &self,
        filter: &PlaceFilter,
        page: Page,
    ) -> impl Future<Output = Result<(Vec<Place>, i64), PlaceRepoError>> + Send;

    /// Any place, hidden or not.
    fn find(&self, id: Uuid) -> impl Future<Output = Result<Option<Place>, PlaceRepoError>> + Send;

    /// Every visible place, for recommendation (spec §7.1: 50-100 places,
    /// filtered in memory).
    fn visible(&self) -> impl Future<Output = Result<Vec<Place>, PlaceRepoError>> + Send;

    /// The places with these ids, hidden ones included; unknown ids are
    /// skipped. The order is unspecified.
    fn find_many(
        &self,
        ids: &[Uuid],
    ) -> impl Future<Output = Result<Vec<Place>, PlaceRepoError>> + Send;

    /// Stores a new visible place without a photo, with its opening hours
    /// and search text, in one transaction.
    fn create(
        &self,
        fields: &PlaceFields,
    ) -> impl Future<Output = Result<Place, PlaceRepoError>> + Send;

    /// Replaces every field, the opening hours and the search text in one
    /// transaction, and bumps `updated_at`. Keeps the photo and the hidden
    /// state. Fails with `NotFound`.
    fn update(
        &self,
        id: Uuid,
        fields: &PlaceFields,
    ) -> impl Future<Output = Result<Place, PlaceRepoError>> + Send;

    /// Hides or shows a place. Idempotent: hiding a hidden place keeps its
    /// first hiding time, and nothing changes when the state is already the
    /// one asked for. Fails with `NotFound`.
    fn set_hidden(
        &self,
        id: Uuid,
        hidden: bool,
    ) -> impl Future<Output = Result<Place, PlaceRepoError>> + Send;

    /// Points the place at photo file `photo_file` (`None`: no photo) and
    /// returns the place with the file name it pointed at before. The old
    /// name is read under a row lock in the same transaction, so two
    /// concurrent calls each get the name the other one replaced, and every
    /// replaced file is reported exactly once. `updated_at` moves only on a
    /// real change. Fails with `NotFound`, `Database` when nothing was saved,
    /// or `Unconfirmed` when the commit itself failed and the change may
    /// have been saved.
    fn set_photo(
        &self,
        id: Uuid,
        photo_file: Option<&str>,
    ) -> impl Future<Output = Result<(Place, Option<String>), PlaceRepoError>> + Send;
}
