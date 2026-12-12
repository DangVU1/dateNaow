//! Use case: set or clear the actor's own private nickname for the partner
//! (plan 3 Task 10, DECISIONS #34).

mod command;
mod handler;

pub use command::SetPartnerNicknameCommand;
pub use handler::SetPartnerNicknameHandler;
