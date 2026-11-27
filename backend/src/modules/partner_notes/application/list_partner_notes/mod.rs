//! Use case: the actor's own notes and partner birthday (spec §6.3).

mod handler;
mod query;

pub use handler::ListPartnerNotesHandler;
pub use query::{ListPartnerNotesQuery, PartnerNotesOverview};
