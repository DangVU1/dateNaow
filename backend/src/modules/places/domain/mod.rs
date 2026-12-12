//! Places domain: place fields and their validation (P39), opening hours,
//! coordinates and the pure recommendation service (spec §7.1, P34,
//! DECISIONS #33). No dependency on Axum, SQLx, tokio or HTTP
//! (CLAUDE.md §3.1); the repository trait is implemented in
//! `infrastructure`.

use std::collections::BTreeMap;

pub mod entities {
    pub mod place;
}
pub mod enums {
    pub mod category;
}
pub mod repositories {
    pub mod place_repository;
}
pub mod services {
    pub mod recommend;
}
pub mod value_objects {
    pub mod geo;
    pub mod opening_hours;
    pub mod place_fields;
}

/// Field name to error codes. Same shape as `shared::error::FieldErrors`,
/// defined here so the domain does not depend on the HTTP layer.
pub type FieldErrors = BTreeMap<String, Vec<String>>;

pub use entities::place::Place;
pub use enums::category::{Category, ParseCategoryError};
pub use repositories::place_repository::{PlaceFilter, PlaceRepoError, PlaceRepository};
pub use services::recommend::{
    DEFAULT_RADIUS_KM, GOOD_RATING_X10, MAX_RESULTS, MIN_CANDIDATES, Ranked, RecommendInput,
    WIDE_RADIUS_KM, Weights, apply_rating_threshold, fits_budget, open_at, recommend, score,
    within_radius,
};
pub use value_objects::geo::{GeoError, GeoPoint, haversine_km, midpoint};
pub use value_objects::opening_hours::{DayRange, HoursError, MAX_RANGES_PER_DAY, OpeningHours};
pub use value_objects::place_fields::{
    MAX_ADDRESS_CHARS, MAX_AREA_CHARS, MAX_NAME_CHARS, MAX_PRICE_VND, MAX_RATING_X10, MAX_TAGS,
    MIN_RATING_X10, PlaceFields, PlaceInput, search_key,
};
