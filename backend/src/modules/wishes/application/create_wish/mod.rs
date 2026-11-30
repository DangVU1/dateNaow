//! Use case: add one free-text line to the actor's own wish list (spec §6.4,
//! P21).

mod command;
mod handler;

pub use command::CreateWishCommand;
pub use handler::CreateWishHandler;
