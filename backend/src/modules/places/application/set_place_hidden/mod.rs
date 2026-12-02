//! Use case (admin): hide a place or show it again (P39). Places are never
//! deleted, because old chat cards still point at them.

mod command;
mod handler;

pub use command::SetPlaceHiddenCommand;
pub use handler::SetPlaceHiddenHandler;
