//! `gifts` module: gift occasions (spec §7.3, P49-P51), the cat's reminders
//! and random gift suggestions, and gift selection (spec §7.4).
//!
//! Plan 4 Tasks 1-2 add the pure domain: the occasion calendar, occasion
//! keys, the cat's timing rules and gift selection. The domain has no
//! dependency on Axum, SQLx, tokio or a clock (CLAUDE.md §3.1). Task 3 adds
//! the gift idea catalogue: its table, repository and admin API. Task 4 adds
//! the reads of other modules that gift selection needs. Task 5 adds each
//! user's occasion state and the chosen-gift history (`gift_occasions`,
//! `gift_history`), the cleanup that "refresh notes" and unlinking run in
//! their transactions, and the hourly sweep of old occasion states (P62).

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod presentation;
