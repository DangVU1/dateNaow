//! SQLx implementations for the wishes module.

pub mod repositories {
    pub mod pg_wish_repository;
}

pub use repositories::pg_wish_repository::{PgWishRepository, delete_all_for_owner_in_tx};
