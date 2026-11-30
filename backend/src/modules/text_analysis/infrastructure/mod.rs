//! SQLx implementations for the text_analysis module.

pub mod repositories {
    pub mod pg_keyword_repository;
    pub mod pg_unrecognized_repository;
}

pub use repositories::pg_keyword_repository::PgKeywordRepository;
pub use repositories::pg_unrecognized_repository::PgUnrecognizedRepository;
