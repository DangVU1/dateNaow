//! Use case (admin): replace every field of a place, its opening hours
//! included, in one transaction (P39).

mod command;
mod handler;

pub use command::UpdatePlaceCommand;
pub use handler::UpdatePlaceHandler;
