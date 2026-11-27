//! Use case: change the text of one of the actor's own wishes. The new text
//! is what later analyses read (P17, spec §6.4).

mod command;
mod handler;

pub use command::UpdateWishCommand;
pub use handler::UpdateWishHandler;
