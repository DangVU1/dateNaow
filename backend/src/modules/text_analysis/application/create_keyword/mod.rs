//! Use case (admin): add an entry to the keyword dictionary (P19). The
//! phrase also leaves the unrecognised list (P15).

mod command;
mod handler;

pub use command::{CreateKeywordCommand, KeywordInput};
pub use handler::CreateKeywordHandler;
