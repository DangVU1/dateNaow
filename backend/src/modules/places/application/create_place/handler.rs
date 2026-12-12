use crate::modules::places::application::PlacesError;
use crate::modules::places::application::create_place::CreatePlaceCommand;
use crate::modules::places::domain::{Place, PlaceRepository};

pub struct CreatePlaceHandler<R> {
    places: R,
}

impl<R: PlaceRepository> CreatePlaceHandler<R> {
    pub fn new(places: R) -> Self {
        Self { places }
    }

    /// `Forbidden` unless the actor is an admin, then `Validation` for
    /// invalid fields. The new place is visible and has no photo.
    pub async fn execute(&self, command: CreatePlaceCommand) -> Result<Place, PlacesError> {
        command.actor.require_admin()?;
        let fields = command.input.validate().map_err(PlacesError::Validation)?;
        Ok(self.places.create(&fields).await?)
    }
}
