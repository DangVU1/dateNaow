use crate::modules::places::application::PlacesError;
use crate::modules::places::application::update_place::UpdatePlaceCommand;
use crate::modules::places::domain::{Place, PlaceRepository};

pub struct UpdatePlaceHandler<R> {
    places: R,
}

impl<R: PlaceRepository> UpdatePlaceHandler<R> {
    pub fn new(places: R) -> Self {
        Self { places }
    }

    /// `Forbidden` unless the actor is an admin, then `Validation` for
    /// invalid fields (checked before the id is looked up), then `NotFound`.
    /// The photo and the hidden state stay as they are.
    pub async fn execute(&self, command: UpdatePlaceCommand) -> Result<Place, PlacesError> {
        command.actor.require_admin()?;
        let fields = command.input.validate().map_err(PlacesError::Validation)?;
        Ok(self.places.update(command.id, &fields).await?)
    }
}
