//! SQLx implementation of the date plans repository, the couple-wide
//! cancel step that `couples` runs inside its unlink transaction (P41), and
//! the hourly sweep of stale locations (P48).

pub mod location_sweep;
pub mod repositories {
    pub mod pg_date_plan_repository;
}

pub use location_sweep::{LOCATION_SWEEP_PERIOD, run_location_sweep};
pub use repositories::pg_date_plan_repository::{
    PgDatePlanRepository, cancel_upcoming_for_couple_in_tx,
};
