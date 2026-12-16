//! Use case (admin): hide a gift idea or show it again (P56). Hidden ideas
//! are never suggested; ideas are never deleted.

mod command;
mod handler;

pub use command::SetGiftIdeaHiddenCommand;
pub use handler::SetGiftIdeaHiddenHandler;
