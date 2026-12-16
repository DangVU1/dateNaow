//! Use case (admin): replace every field of a gift idea (P56).

mod command;
mod handler;

pub use command::UpdateGiftIdeaCommand;
pub use handler::UpdateGiftIdeaHandler;
