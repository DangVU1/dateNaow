//! Use case: set or clear the couple's shared anniversary (P24).

mod command;
mod handler;

pub use command::UpdateAnniversaryCommand;
pub use handler::{EARLIEST_ANNIVERSARY, UpdateAnniversaryHandler};
