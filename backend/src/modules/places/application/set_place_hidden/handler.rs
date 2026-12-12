use crate::modules::places::application::PlacesError;
use crate::modules::places::application::set_place_hidden::SetPlaceHiddenCommand;
use crate::modules::places::domain::{Place, PlaceRepository};

pub struct SetPlaceHiddenHandler<R> {
    places: R,
}

impl<R: PlaceRepository> SetPlaceHiddenHandler<R> {
    pub fn new(places: R) -> Self {
        Self { places }
    }

    /// `Forbidden` unless the actor is an admin, then `NotFound`. Idempotent:
    /// asking for the state the place is already in succeeds and changes
    /// nothing (a hidden place keeps its first hiding time).
    pub async fn execute(&self, command: SetPlaceHiddenCommand) -> Result<Place, PlacesError> {
        command.actor.require_admin()?;
        Ok(self.places.set_hidden(command.id, command.hidden).await?)
    }
}
