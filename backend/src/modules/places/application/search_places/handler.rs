use crate::modules::places::application::search_places::SearchPlacesQuery;
use crate::modules::places::application::{PlacesError, filters};
use crate::modules::places::domain::{Place, PlaceFilter, PlaceRepository};
use crate::shared::error::FieldErrors;
use crate::shared::pagination::Paged;

pub struct SearchPlacesHandler<R> {
    places: R,
}

impl<R: PlaceRepository> SearchPlacesHandler<R> {
    pub fn new(places: R) -> Self {
        Self { places }
    }

    /// Only visible places, ordered by name. `Validation` for a bad `q`
    /// (`invalid` when only punctuation, `too_long` above 60 characters),
    /// `district` (`too_long`) or `page`/`per_page` (`invalid`,
    /// `out_of_range`).
    ///
    /// `q` is compared without accents and case against the name, address
    /// and district together, so `pho` finds `Phở Hòa`; it is matched
    /// literally (no wildcards). `district` is matched exactly.
    pub async fn execute(&self, query: SearchPlacesQuery) -> Result<Paged<Place>, PlacesError> {
        let mut errors = FieldErrors::new();
        let search = filters::search(query.q.as_deref(), &mut errors);
        let district = filters::district(query.district.as_deref(), &mut errors);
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
            district,
            hidden: Some(false),
        };
        let (items, total) = self.places.list(&filter, page).await?;
        Ok(Paged::new(items, page, total))
    }
}
