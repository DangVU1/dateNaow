//! Use case (admin): replace every field of a dictionary entry. The new
//! phrase also leaves the unrecognised list (P15).

mod command;
mod handler;

pub use command::UpdateKeywordCommand;
pub use handler::UpdateKeywordHandler;
