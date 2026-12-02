use crate::modules::places::application::list_places_admin::ListPlacesAdminQuery;
use crate::modules::places::application::{PlacesError, filters};
use crate::modules::places::domain::{Place, PlaceFilter, PlaceRepository};
use crate::shared::error::FieldErrors;
use crate::shared::pagination::Paged;

pub struct ListPlacesAdminHandler<R> {
    places: R,
}

impl<R: PlaceRepository> ListPlacesAdminHandler<R> {
    pub fn new(places: R) -> Self {
        Self { places }
    }

    /// `Forbidden` unless the actor is an admin. Then `Validation` for a bad
    /// `q` (`invalid`, `too_long`), `hidden` (`invalid_choice`) or
    /// `page`/`per_page` (`invalid`, `out_of_range`). Ordered by name; `q`
    /// works as in place search.
    pub async fn execute(&self, query: ListPlacesAdminQuery) -> Result<Paged<Place>, PlacesError> {
        query.actor.require_admin()?;

        let mut errors = FieldErrors::new();
        let search = filters::search(query.q.as_deref(), &mut errors);
        let hidden = filters::hidden(query.hidden.as_deref(), &mut errors);
        let page = filters::page(
            query.page.as_deref(),
            query.per_page.as_deref(),
            &mut errors,
        );
        let Some(page) = page.filter(|_| errors.is_empty()) else {
            return Err(PlacesError::Validation(errors));
        };

        let filter = PlaceFilter {
            search,
            district: None,
            hidden,
        };
        let (items, total) = self.places.list(&filter, page).await?;
        Ok(Paged::new(items, page, total))
    }
}
