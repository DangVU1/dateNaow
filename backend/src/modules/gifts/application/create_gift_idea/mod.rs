//! Use case (admin): add a gift idea to the catalogue (P56).

mod command;
mod handler;

pub use command::{CreateGiftIdeaCommand, GiftIdeaDraft};
pub use handler::CreateGiftIdeaHandler;
