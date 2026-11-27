//! Records the unrecognised phrases of a saved text (P15, P17).

mod command;
mod handler;

pub use command::RecordUnrecognizedCommand;
pub use handler::{RecordUnrecognizedHandler, UserKeySecret, user_key};
