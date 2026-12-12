//! Couples application layer: the module's error type and its use cases.
//! Every use case reads the user id from the actor, never from the client.

pub mod answer_note_prompt;
pub mod create_invite;
pub mod error;
pub mod get_my_couple;
pub mod get_my_nickname_for_partner;
pub mod get_partner;
pub mod list_note_prompts;
pub mod ports;
pub mod redeem_invite;
pub mod set_partner_nickname;
#[cfg(test)]
pub(crate) mod test_support;
pub mod unlink;
pub mod update_anniversary;

pub use error::CouplesError;
pub use ports::{DatePlanEvents, NoopDatePlanEvents};
