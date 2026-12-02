//! Use case (admin): add a place to the catalogue, with its opening hours
//! (P39).

mod command;
mod handler;

#[cfg(test)]
pub(crate) use command::tests::draft;
pub use command::{CreatePlaceCommand, HoursDraft, PlaceDraft};
pub use handler::CreatePlaceHandler;
