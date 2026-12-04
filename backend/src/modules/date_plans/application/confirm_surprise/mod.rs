//! Use case: the creator of a surprise plan chooses its place directly,
//! from the catalogue or typed in (P36: surprise plans have no chat).

mod command;
mod handler;

pub use command::ConfirmSurpriseCommand;
pub use handler::ConfirmSurpriseHandler;
