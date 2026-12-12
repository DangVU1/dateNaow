//! `gifts` module: gift occasions (spec §7.3, P49-P51), the cat's reminders
//! and random gift suggestions, and gift selection (spec §7.4).
//!
//! Plan 4 Task 1 adds the pure domain only: the occasion calendar, occasion
//! keys and the cat's timing rules. No dependency on Axum, SQLx, tokio or a
//! clock (CLAUDE.md §3.1).

pub mod domain;
