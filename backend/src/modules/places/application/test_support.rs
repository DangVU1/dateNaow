//! Hand-written in-memory fakes for the use-case unit tests: a
//! `PlaceRepository` and a `PhotoFiles`. Both record every call, so tests
//! can prove that nothing reached storage.

use std::sync::{Arc, Mutex};

use uuid::Uuid;

use crate::modules::places::application::photo_format::PhotoFormat;
use crate::modules::places::application::ports::PhotoFiles;
use crate::modules::places::domain::{
    Place, PlaceFields, PlaceFilter, PlaceRepoError, PlaceRepository,
};
use crate::shared::pagination::Page;

#[derive(Default)]
pub struct FakePlaces {
    places: Mutex<Vec<Place>>,
    calls: Mutex<Vec<&'static str>>,
    /// When set, `set_photo` applies the change and then fails with
    /// `Unconfirmed`, like a commit whose reply was lost.
    set_photo_unconfirmed: std::sync::atomic::AtomicBool,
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

    /// Makes every later `set_photo` store the change, then report
    /// `Unconfirmed`.
    pub fn fail_set_photo_after_storing(&self) {
        self.set_photo_unconfirmed
            .store(true, std::sync::atomic::Ordering::SeqCst);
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

    async fn set_photo(
        &self,
        id: Uuid,
        photo_file: Option<&str>,
    ) -> Result<(Place, Option<String>), PlaceRepoError> {
        self.record("set_photo");
        let mut places = self.places.lock().expect("places mutex");
        let place = places
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or(PlaceRepoError::NotFound)?;
        let previous = std::mem::replace(&mut place.photo_file, photo_file.map(str::to_owned));
        if self
            .set_photo_unconfirmed
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            return Err(PlaceRepoError::Unconfirmed("commit reply lost".into()));
        }
        Ok((place.clone(), previous))
    }
}

/// Photo files in memory, named `photo-{n}.{ext}` in save order.
#[derive(Default)]
pub struct FakePhotoFiles {
    saved: Mutex<Vec<String>>,
    deleted: Mutex<Vec<String>>,
}

impl FakePhotoFiles {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Every name handed out by `save`, in order.
    pub fn saved(&self) -> Vec<String> {
        self.saved.lock().expect("saved mutex").clone()
    }

    /// Every name passed to `delete`, in order.
    pub fn deleted(&self) -> Vec<String> {
        self.deleted.lock().expect("deleted mutex").clone()
    }
}

impl PhotoFiles for Arc<FakePhotoFiles> {
    async fn save(&self, _bytes: &[u8], format: PhotoFormat) -> std::io::Result<String> {
        let mut saved = self.saved.lock().expect("saved mutex");
        let name = format!("photo-{}.{}", saved.len() + 1, format.extension());
        saved.push(name.clone());
        Ok(name)
    }

    async fn delete(&self, name: &str) {
        self.deleted
            .lock()
            .expect("deleted mutex")
            .push(name.to_owned());
    }
}
