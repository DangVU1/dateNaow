//! SQLx implementations for the partner_notes module.

pub mod repositories {
    pub mod pg_partner_note_repository;
}

pub use repositories::pg_partner_note_repository::{
    PgPartnerNoteRepository, delete_all_for_author_in_tx,
};
