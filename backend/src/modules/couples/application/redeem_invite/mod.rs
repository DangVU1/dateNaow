//! Use case: enter someone's invite code and link with them (spec §6.2,
//! P14).

mod command;
mod handler;

pub use command::RedeemInviteCommand;
pub use handler::{MAX_CODE_INPUT_CHARS, RedeemInviteHandler};
