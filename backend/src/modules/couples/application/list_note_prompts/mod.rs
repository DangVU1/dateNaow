//! Use case: the questions the cat has pending about the actor's notes,
//! `refresh` first (P25).

mod handler;
mod query;

pub use handler::ListNotePromptsHandler;
pub use query::ListNotePromptsQuery;
