//! `PlaceCatalog`: how other modules read the catalogue (P44). A struct, not
//! a trait: `date_plans` uses it for recommendation and for the place cards
//! of the chat.

use uuid::Uuid;

use crate::modules::places::application::PlacesError;
use crate::modules::places::domain::{Place, PlaceRepository};

pub struct PlaceCatalog<R> {
    places: R,
}

impl<R: PlaceRepository> PlaceCatalog<R> {
    pub fn new(places: R) -> Self {
        Self { places }
    }

    /// Every visible place with its opening hours: one query for the places
    /// and one for the hours (no N+1). Hidden places are never recommended.
    pub async fn visible_places(&self) -> Result<Vec<Place>, PlacesError> {
        Ok(self.places.visible().await?)
    }

    /// The place if it exists and is visible, e.g. before a card from search
    /// is added to a chat.
    pub async fn visible_by_id(&self, id: Uuid) -> Result<Option<Place>, PlacesError> {
        Ok(self.places.find(id).await?.filter(|place| !place.hidden))
    }

    /// The places with these ids, **hidden ones included** (the chat card of
    /// a place hidden later still shows, dimmed: P35). Unknown ids are
    /// skipped; the order is unspecified. No query for an empty list.
    pub async fn by_ids(&self, ids: &[Uuid]) -> Result<Vec<Place>, PlacesError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        Ok(self.places.find_many(ids).await?)
    }
}
