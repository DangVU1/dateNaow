//! SQLx implementations for the places module.

pub mod repositories {
    pub mod pg_place_repository;
}

pub use repositories::pg_place_repository::PgPlaceRepository;
