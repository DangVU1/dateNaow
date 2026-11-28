//! Use case: open a new invite code for the actor, replacing any open one
//! (P14).

mod command;
mod handler;

pub use command::CreateInviteCommand;
pub use handler::{CreateInviteHandler, INVITE_LIFETIME, MAX_ATTEMPTS};
