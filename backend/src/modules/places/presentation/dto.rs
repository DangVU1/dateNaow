//! Request and response shapes of the place API. None of these types derive
//! `Debug`, so coordinates and search texts cannot end up in a log by
//! accident (P43). `PlaceCardResponse`, the shape users see, has no
//! coordinates.

use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

use crate::modules::places::application::create_place::{HoursDraft, PlaceDraft};
use crate::modules::places::domain::{DayRange, Place};
use crate::shared::pagination::Paged;

/// Path under which place photos are served (plan 3 Task 3).
const PHOTO_PATH: &str = "/media/places/";

/// The five place categories, for the OpenAPI document only: the domain
/// `Category` stays free of `utoipa`. Requests carry the category as text,
/// so an unknown value answers 422 `invalid_choice`.
#[derive(ToSchema)]
#[schema(as = PlaceCategory)]
#[allow(dead_code)]
#[serde(rename_all = "snake_case")]
pub enum PlaceCategorySchema {
    Food,
    Cafe,
    Bar,
    Activity,
    Other,
}

/// Query of `GET /api/v1/places`. Values are validated by the use case, so
/// a bad value answers 422 with the field name.
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SearchPlacesParams {
    /// Finds places whose name, address or district contains this text,
    /// ignoring accents, case and punctuation (`pho` finds `Phở Hòa`). No
    /// wildcards. 1-60 characters after that (`invalid` when only
    /// punctuation is left, `too_long`). Missing or blank: every place.
    #[param(example = "pho")]
    pub q: Option<String>,
    /// Exact district, e.g. `Quận 1` (at most 50 characters: `too_long`).
    #[param(example = "Quận 1")]
    pub district: Option<String>,
    /// Starts at 1 (default 1). Not a whole number: 422 `invalid`.
    #[param(value_type = Option<u32>, minimum = 1, example = 1)]
    pub page: Option<String>,
    /// 1-100 (default 50). Not a whole number: 422 `invalid`.
    #[param(value_type = Option<u32>, minimum = 1, maximum = 100, example = 50)]
    pub per_page: Option<String>,
}

/// Query of `GET /api/v1/admin/places`.
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminPlacesParams {
    /// As in `GET /api/v1/places`, hidden places included.
    #[param(example = "pho")]
    pub q: Option<String>,
    /// `true`: only hidden places; `false`: only visible ones (anything else:
    /// `invalid_choice`). Missing: both.
    #[param(value_type = Option<bool>, example = false)]
    pub hidden: Option<String>,
    /// Starts at 1 (default 1). Not a whole number: 422 `invalid`.
    #[param(value_type = Option<u32>, minimum = 1, example = 1)]
    pub page: Option<String>,
    /// 1-100 (default 50). Not a whole number: 422 `invalid`.
    #[param(value_type = Option<u32>, minimum = 1, maximum = 100, example = 50)]
    pub per_page: Option<String>,
}

/// Body of `PUT /api/v1/admin/places/{id}/photo` (`multipart/form-data`),
/// for the OpenAPI document only: the handler reads the parts itself.
#[derive(ToSchema)]
#[allow(dead_code)]
pub struct PlacePhotoUpload {
    /// The only part. JPEG, PNG or WebP, at most 2 MiB (2 097 152 bytes).
    /// The format is recognised from the first bytes; the file name and the
    /// part's `Content-Type` are ignored. Stored as uploaded: photos straight
    /// from a phone can carry the location where they were taken (EXIF), so
    /// prefer an exported copy or a screenshot.
    #[schema(value_type = String, format = Binary)]
    pub photo: Vec<u8>,
}

/// One opening range. A range with `closes_at` at or before `opens_at`
/// ends after midnight, on the next day (`18:00`-`02:00`).
#[derive(Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OpeningHoursEntry {
    /// 0 = Monday ... 6 = Sunday.
    #[schema(minimum = 0, maximum = 6, example = 5)]
    pub weekday: i64,
    /// `HH:MM`, 00:00-23:59.
    #[schema(example = "18:00")]
    pub opens_at: String,
    /// `HH:MM`, 00:00-23:59, different from `opens_at`.
    #[schema(example = "02:00")]
    pub closes_at: String,
}

impl From<OpeningHoursEntry> for HoursDraft {
    fn from(entry: OpeningHoursEntry) -> Self {
        Self {
            weekday: entry.weekday,
            opens_at: entry.opens_at,
            closes_at: entry.closes_at,
        }
    }
}

impl From<&DayRange> for OpeningHoursEntry {
    fn from(range: &DayRange) -> Self {
        Self {
            weekday: i64::from(range.weekday),
            opens_at: range.opens_at.format("%H:%M").to_string(),
            closes_at: range.closes_at.format("%H:%M").to_string(),
        }
    }
}

/// Body of `POST /api/v1/admin/places` and `PATCH /api/v1/admin/places/{id}`
/// (PATCH replaces every field and the opening hours). A missing field
/// answers 422 `required` with its name; a value of the wrong type is 400
/// `invalid_json`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceRequest {
    /// 1-100 characters, one line.
    #[serde(default)]
    #[schema(example = "Cà phê Mây", required = true)]
    pub name: String,
    /// 1-200 characters, one line.
    #[serde(default)]
    #[schema(example = "12 Lê Lợi, Bến Nghé", required = true)]
    pub address: String,
    /// One of the usual district names (`Quận 1`, `Bình Thạnh`...) or any
    /// other 1-50 characters.
    #[serde(default)]
    #[schema(example = "Quận 1", required = true)]
    pub district: String,
    /// Latitude inside the TP.HCM box, 10.3-11.2.
    #[serde(default)]
    #[schema(value_type = f64, example = 10.7725, required = true)]
    pub lat: Option<f64>,
    /// Longitude inside the TP.HCM box, 106.3-107.1.
    #[serde(default)]
    #[schema(value_type = f64, example = 106.698, required = true)]
    pub lng: Option<f64>,
    /// Lowest price per person in VND, 0-100 000 000.
    #[serde(default)]
    #[schema(value_type = i64, example = 50000, required = true)]
    pub price_min_vnd: Option<i64>,
    /// Highest price per person in VND, at least `price_min_vnd`.
    #[serde(default)]
    #[schema(value_type = i64, example = 120000, required = true)]
    pub price_max_vnd: Option<i64>,
    /// 1.0-5.0 in steps of 0.1 (4.25: `out_of_range`).
    #[serde(default)]
    #[schema(value_type = f64, example = 4.3, required = true)]
    pub rating: Option<f64>,
    #[serde(default)]
    #[schema(value_type = PlaceCategorySchema, example = "cafe", required = true)]
    pub category: String,
    /// At most 10 dictionary-style phrases; stored normalised, without
    /// duplicates. Missing or `null`: no tags.
    #[serde(default)]
    #[schema(example = json!(["lãng mạn", "yên tĩnh"]))]
    pub tags: Option<Vec<String>>,
    /// At most two ranges per weekday, not overlapping (overnight ranges
    /// included). Missing, `null` or empty: hours unknown.
    #[serde(default)]
    pub opening_hours: Option<Vec<OpeningHoursEntry>>,
}

impl From<PlaceRequest> for PlaceDraft {
    fn from(request: PlaceRequest) -> Self {
        Self {
            name: request.name,
            address: request.address,
            district: request.district,
            lat: request.lat,
            lng: request.lng,
            price_min_vnd: request.price_min_vnd,
            price_max_vnd: request.price_max_vnd,
            rating: request.rating,
            category: request.category,
            tags: request.tags.unwrap_or_default(),
            opening_hours: request
                .opening_hours
                .unwrap_or_default()
                .into_iter()
                .map(Into::into)
                .collect(),
        }
    }
}

fn photo_url(place: &Place) -> Option<String> {
    place
        .photo_file
        .as_ref()
        .map(|file| format!("{PHOTO_PATH}{file}"))
}

/// A visible place as any signed-in user sees it: no coordinates and no
/// opening hours.
#[derive(Serialize, ToSchema)]
pub struct PlaceCardResponse {
    /// A UUID.
    #[schema(value_type = String, example = "01936f3a-1b2c-7d4e-8f00-112233445566")]
    pub id: Uuid,
    #[schema(example = "Cà phê Mây")]
    pub name: String,
    #[schema(example = "12 Lê Lợi, Bến Nghé")]
    pub address: String,
    #[schema(example = "Quận 1")]
    pub district: String,
    #[schema(example = 50000)]
    pub price_min_vnd: i64,
    #[schema(example = 120000)]
    pub price_max_vnd: i64,
    /// 1.0-5.0.
    #[schema(example = 4.3)]
    pub rating: f64,
    #[schema(value_type = PlaceCategorySchema, example = "cafe")]
    pub category: &'static str,
    #[schema(example = json!(["lãng mạn", "yên tĩnh"]))]
    pub tags: Vec<String>,
    /// `/media/places/{file}`, or `null` without a photo.
    #[schema(example = json!(null))]
    pub photo_url: Option<String>,
}

impl From<Place> for PlaceCardResponse {
    fn from(place: Place) -> Self {
        let photo_url = photo_url(&place);
        let rating = place.fields.rating();
        let fields = place.fields;
        Self {
            id: place.id,
            name: fields.name,
            address: fields.address,
            district: fields.area,
            price_min_vnd: fields.price_min_vnd,
            price_max_vnd: fields.price_max_vnd,
            rating,
            category: fields.category.as_str(),
            tags: fields.tags,
            photo_url,
        }
    }
}

/// Every field of a place, for admins.
#[derive(Serialize, ToSchema)]
pub struct AdminPlaceResponse {
    /// A UUID.
    #[schema(value_type = String, example = "01936f3a-1b2c-7d4e-8f00-112233445566")]
    pub id: Uuid,
    #[schema(example = "Cà phê Mây")]
    pub name: String,
    #[schema(example = "12 Lê Lợi, Bến Nghé")]
    pub address: String,
    #[schema(example = "Quận 1")]
    pub district: String,
    #[schema(example = 10.7725)]
    pub lat: f64,
    #[schema(example = 106.698)]
    pub lng: f64,
    #[schema(example = 50000)]
    pub price_min_vnd: i64,
    #[schema(example = 120000)]
    pub price_max_vnd: i64,
    /// 1.0-5.0.
    #[schema(example = 4.3)]
    pub rating: f64,
    #[schema(value_type = PlaceCategorySchema, example = "cafe")]
    pub category: &'static str,
    #[schema(example = json!(["lãng mạn", "yên tĩnh"]))]
    pub tags: Vec<String>,
    /// `/media/places/{file}`, or `null` without a photo.
    #[schema(example = json!(null))]
    pub photo_url: Option<String>,
    /// Hidden places are never recommended nor found by users.
    #[schema(example = false)]
    pub hidden: bool,
    /// Ordered by weekday, then opening time. Empty: hours unknown.
    pub opening_hours: Vec<OpeningHoursEntry>,
}

impl From<Place> for AdminPlaceResponse {
    fn from(place: Place) -> Self {
        let photo_url = photo_url(&place);
        let rating = place.fields.rating();
        let fields = place.fields;
        Self {
            id: place.id,
            name: fields.name,
            address: fields.address,
            district: fields.area,
            lat: fields.location.lat,
            lng: fields.location.lng,
            price_min_vnd: fields.price_min_vnd,
            price_max_vnd: fields.price_max_vnd,
            rating,
            category: fields.category.as_str(),
            tags: fields.tags,
            photo_url,
            hidden: place.hidden,
            opening_hours: fields.hours.ranges.iter().map(Into::into).collect(),
        }
    }
}

/// One page of visible places, ordered by name.
#[derive(Serialize, ToSchema)]
pub struct PlaceCardListResponse {
    pub items: Vec<PlaceCardResponse>,
    #[schema(example = 1)]
    pub page: u32,
    #[schema(example = 50)]
    pub per_page: u32,
    /// Number of places matching the filter over all pages.
    #[schema(example = 12)]
    pub total: i64,
}

impl From<Paged<Place>> for PlaceCardListResponse {
    fn from(paged: Paged<Place>) -> Self {
        Self {
            items: paged.items.into_iter().map(Into::into).collect(),
            page: paged.page,
            per_page: paged.per_page,
            total: paged.total,
        }
    }
}

/// One page of places for admins, ordered by name.
#[derive(Serialize, ToSchema)]
pub struct AdminPlaceListResponse {
    pub items: Vec<AdminPlaceResponse>,
    #[schema(example = 1)]
    pub page: u32,
    #[schema(example = 50)]
    pub per_page: u32,
    /// Number of places matching the filter over all pages.
    #[schema(example = 60)]
    pub total: i64,
}

impl From<Paged<Place>> for AdminPlaceListResponse {
    fn from(paged: Paged<Place>) -> Self {
        Self {
            items: paged.items.into_iter().map(Into::into).collect(),
            page: paged.page,
            per_page: paged.per_page,
            total: paged.total,
        }
    }
}

#[cfg(test)]
mod tests {
    use utoipa::PartialSchema;

    use crate::modules::places::domain::Category;

    use super::PlaceCategorySchema;

    #[test]
    fn category_schema_lists_exactly_the_domain_categories() {
        let schema = serde_json::to_value(PlaceCategorySchema::schema()).expect("schema json");
        let listed: Vec<&str> = schema["enum"]
            .as_array()
            .expect("enum")
            .iter()
            .map(|v| v.as_str().expect("string"))
            .collect();
        let domain: Vec<&str> = Category::ALL.iter().map(|c| c.as_str()).collect();
        assert_eq!(listed, domain);
    }
}
