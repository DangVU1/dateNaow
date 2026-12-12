//! Places application layer: the admin use cases of the catalogue (P39),
//! place search for signed-in users, and `PlaceCatalog`, the read service
//! other modules use (P44). The admin use cases call
//! `actor.require_admin()` before anything else (P29).

#[cfg(test)]
mod admin_use_cases_tests;
pub mod create_place;
pub mod error;
mod filters;
pub mod get_place_admin;
pub mod list_places_admin;
pub mod photo_format;
pub mod ports;
pub mod search_places;
pub mod services {
    pub mod place_catalog;
}
pub mod set_place_hidden;
pub mod set_place_photo;
#[cfg(test)]
pub(crate) mod test_support;
pub mod update_place;

pub use error::PlacesError;
pub use filters::MAX_SEARCH_CHARS;
pub use services::place_catalog::PlaceCatalog;
