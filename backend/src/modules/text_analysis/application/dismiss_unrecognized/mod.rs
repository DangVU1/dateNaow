//! Use case (admin): "Bỏ qua" an unrecognised phrase. It is deleted with its
//! user keys and may come back once 3 users write it again (P15).

mod command;
mod handler;

pub use command::DismissUnrecognizedCommand;
pub use handler::DismissUnrecognizedHandler;
