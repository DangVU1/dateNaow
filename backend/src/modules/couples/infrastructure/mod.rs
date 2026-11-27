//! SQLx implementations for the couples module.

pub mod repositories {
    pub mod pg_couple_repository;
}

pub use repositories::pg_couple_repository::PgCoupleRepository;
