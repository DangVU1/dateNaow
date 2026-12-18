//! SQLx implementations for the gifts module, the cleanup steps that
//! `couples` runs in its "refresh notes" and unlink transactions, and the
//! hourly sweep of old occasion states (P62).

pub mod cleanup;
pub mod repositories {
    pub mod pg_gift_idea_repository;
    pub mod pg_gift_occasion_repository;
}

pub use cleanup::{
    OCCASION_SWEEP_PERIOD, delete_for_refresh_in_tx, delete_occasions_for_users_in_tx,
    delete_stale_occasions, run_occasion_sweep,
};
pub use repositories::pg_gift_idea_repository::PgGiftIdeaRepository;
pub use repositories::pg_gift_occasion_repository::PgGiftOccasionRepository;
