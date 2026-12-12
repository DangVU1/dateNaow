use crate::modules::places::application::PlacesError;
use crate::modules::places::application::photo_format::{MAX_PHOTO_BYTES, sniff};
use crate::modules::places::application::ports::PhotoFiles;
use crate::modules::places::application::set_place_photo::SetPlacePhotoCommand;
use crate::modules::places::domain::{Place, PlaceRepoError, PlaceRepository};
use crate::shared::error::FieldErrors;

pub struct SetPlacePhotoHandler<R, F> {
    places: R,
    files: F,
}

impl<R: PlaceRepository, F: PhotoFiles> SetPlacePhotoHandler<R, F> {
    pub fn new(places: R, files: F) -> Self {
        Self { places, files }
    }

    /// `Forbidden` unless the actor is an admin, then `PhotoTooLarge` or
    /// `Validation` (`photo`: `unsupported_type`), then `NotFound`.
    ///
    /// Order (P39): the new file is written first; the place then points at
    /// it in one transaction that reads the old name under a row lock; the
    /// old file is deleted only after that commit, and the new file is
    /// deleted again if the database update fails. Removing a photo that is
    /// not there succeeds and changes nothing.
    ///
    /// Accepted residual risk: if the request is cancelled (client gone or
    /// the request timeout) between saving and the database update, or
    /// between the commit and deleting the old file, an unreferenced file
    /// stays on disk. It is never served under a known name and only costs
    /// disk space.
    pub async fn execute(&self, command: SetPlacePhotoCommand) -> Result<Place, PlacesError> {
        command.actor.require_admin()?;
        let new_file = match command.photo {
            Some(bytes) => Some(self.save(&bytes).await?),
            None => None,
        };

        match self.places.set_photo(command.id, new_file.as_deref()).await {
            Ok((place, previous)) => {
                if let Some(previous) = previous
                    && new_file.as_ref() != Some(&previous)
                {
                    self.files.delete(&previous).await;
                }
                Ok(place)
            }
            // The change may be saved: the place may point at the new file,
            // so neither file is deleted (an orphan is harmless, a dangling
            // `photo_url` is not).
            Err(error @ PlaceRepoError::Unconfirmed(_)) => Err(error.into()),
            Err(error) => {
                if let Some(new_file) = &new_file {
                    self.files.delete(new_file).await;
                }
                Err(error.into())
            }
        }
    }

    /// Checks the size and the format, then stores the file.
    async fn save(&self, bytes: &[u8]) -> Result<String, PlacesError> {
        if bytes.len() > MAX_PHOTO_BYTES {
            return Err(PlacesError::PhotoTooLarge);
        }
        let format = sniff(bytes).ok_or_else(|| {
            let mut fields = FieldErrors::new();
            fields.insert("photo".to_owned(), vec!["unsupported_type".to_owned()]);
            PlacesError::Validation(fields)
        })?;
        self.files
            .save(bytes, format)
            .await
            .map_err(|error| PlacesError::Internal(Box::new(error)))
    }
}
