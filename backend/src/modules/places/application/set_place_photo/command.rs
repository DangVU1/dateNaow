use uuid::Uuid;

use crate::shared::actor::Actor;

/// No `Debug`: it would print the whole photo.
pub struct SetPlacePhotoCommand {
    pub actor: Actor,
    pub id: Uuid,
    /// The uploaded file; `None` removes the photo.
    pub photo: Option<Vec<u8>>,
}
