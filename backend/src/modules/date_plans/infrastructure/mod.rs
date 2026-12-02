//! SQLx implementation of the date plans repository.

pub mod repositories {
    pub mod pg_date_plan_repository;
}

pub use repositories::pg_date_plan_repository::PgDatePlanRepository;
