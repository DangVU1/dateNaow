//! Partner-notes application layer: the module's error type and its use
//! cases. Every use case reads the author id from the actor, never from the
//! client (P23).

pub mod clear_partner_birthday;
pub mod create_partner_note;
pub mod delete_partner_note;
pub mod error;
pub mod get_partner_facts;
pub mod get_partner_tags;
pub mod list_partner_notes;
pub mod set_partner_birthday;
#[cfg(test)]
pub(crate) mod test_support;
pub mod update_partner_note;

pub use error::PartnerNotesError;
