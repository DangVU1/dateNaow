//! Use case: add a note to the actor's own "Về người ấy" (spec §6.3, P21).

mod command;
mod handler;

pub use command::CreatePartnerNoteCommand;
pub use handler::CreatePartnerNoteHandler;
