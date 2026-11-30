//! Use case: end the actor's couple for both partners (spec §6.2, P25).

mod command;
mod handler;

pub use command::UnlinkCommand;
pub use handler::UnlinkHandler;
