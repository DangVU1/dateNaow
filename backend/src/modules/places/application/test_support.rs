//! A hand-written in-memory `PlaceRepository` for the use-case unit tests.
//! It records every call, so tests can prove that nothing reached storage.

use std::sync::{Arc, Mutex};

use uuid::Uuid;

use crate::modules::places::domain::{
    Place, PlaceFields, PlaceFilter, PlaceRepoError, PlaceRepository,
};
use crate::shared::pagination::Page;

#[derive(Default)]
pub struct FakePlaces {
    places: Mutex<Vec<Place>>,
    calls: Mutex<Vec<&'static str>>,
}

impl FakePlaces {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Every repository method called so far, in order.
    pub fn calls(&self) -> Vec<&'static str> {
        self.calls.lock().expect("calls mutex").clone()
    }

    /// Adds a place directly, bypassing the use cases.
    pub fn insert(&self, place: Place) {
        self.places.lock().expect("places mutex").push(place);
    }

    fn record(&self, call: &'static str) {
        self.calls.lock().expect("calls mutex").push(call);
    }

    fn all(&self) -> Vec<Place> {
        self.places.lock().expect("places mutex").clone()
    }
}

impl PlaceRepository for Arc<FakePlaces> {
    async fn list(
        &self,
        filter: &PlaceFilter,
        page: Page,
    ) -> Result<(Vec<Place>, i64), PlaceRepoError> {
        self.record("list");
        let mut matching: Vec<Place> = self
            .all()
            .into_iter()
            .filter(|p| filter.hidden.is_none_or(|hidden| p.hidden == hidden))
            .filter(|p| {
                filter
                    .district
                    .as_ref()
                    .is_none_or(|district| &p.fields.area == district)
            })
            .filter(|p| {
                filter
                    .search
                    .as_ref()
                    .is_none_or(|key| p.fields.search_text().contains(key.as_str()))
            })
            .collect();
        matching.sort_by(|a, b| a.fields.name.cmp(&b.fields.name).then(a.id.cmp(&b.id)));
        let total = i64::try_from(matching.len()).expect("fits");
        let offset = usize::try_from(page.offset()).expect("fits");
        let limit = usize::try_from(page.limit()).expect("fits");
        let items = matching.into_iter().skip(offset).take(limit).collect();
        Ok((items, total))
    }

    async fn find(&self, id: Uuid) -> Result<Option<Place>, PlaceRepoError> {
        self.record("find");
        Ok(self.all().into_iter().find(|p| p.id == id))
    }

    async fn visible(&self) -> Result<Vec<Place>, PlaceRepoError> {
        self.record("visible");
        Ok(self.all().into_iter().filter(|p| !p.hidden).collect())
    }

    async fn find_many(&self, ids: &[Uuid]) -> Result<Vec<Place>, PlaceRepoError> {
        self.record("find_many");
        Ok(self
            .all()
            .into_iter()
            .filter(|p| ids.contains(&p.id))
            .collect())
    }

    async fn create(&self, fields: &PlaceFields) -> Result<Place, PlaceRepoError> {
        self.record("create");
        let mut places = self.places.lock().expect("places mutex");
        let place = Place {
            id: Uuid::from_u128(places.len() as u128 + 1),
            fields: fields.clone(),
            photo_file: None,
            hidden: false,
        };
        places.push(place.clone());
        Ok(place)
    }

    async fn update(&self, id: Uuid, fields: &PlaceFields) -> Result<Place, PlaceRepoError> {
        self.record("update");
        let mut places = self.places.lock().expect("places mutex");
        let place = places
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or(PlaceRepoError::NotFound)?;
        place.fields = fields.clone();
        Ok(place.clone())
    }

    async fn set_hidden(&self, id: Uuid, hidden: bool) -> Result<Place, PlaceRepoError> {
        self.record("set_hidden");
        let mut places = self.places.lock().expect("places mutex");
        let place = places
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or(PlaceRepoError::NotFound)?;
        place.hidden = hidden;
        Ok(place.clone())
    }
}
