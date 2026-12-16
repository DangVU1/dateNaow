//! SQLx implementations for the gifts module.

pub mod repositories {
    pub mod pg_gift_idea_repository;
}

pub use repositories::pg_gift_idea_repository::PgGiftIdeaRepository;
