use crate::modules::places::application::PlacesError;
use crate::modules::places::application::get_place_admin::GetPlaceAdminQuery;
use crate::modules::places::domain::{Place, PlaceRepository};

pub struct GetPlaceAdminHandler<R> {
    places: R,
}

impl<R: PlaceRepository> GetPlaceAdminHandler<R> {
    pub fn new(places: R) -> Self {
        Self { places }
    }

    /// `Forbidden` unless the actor is an admin, then `NotFound`.
    pub async fn execute(&self, query: GetPlaceAdminQuery) -> Result<Place, PlacesError> {
        query.actor.require_admin()?;
        self.places
            .find(query.id)
            .await?
            .ok_or(PlacesError::NotFound)
    }
}
