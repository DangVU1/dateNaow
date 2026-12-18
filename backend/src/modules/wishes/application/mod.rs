//! Wishes application layer: the module's error type and its use cases.
//! Every use case reads the owner id from the actor, never from the client
//! (P23). The one exception, `get_wishes_for_giver`, reads the wishes of the
//! giver's linked partner for gift selection, and checks the link itself.

pub mod create_wish;
pub mod delete_wish;
pub mod error;
pub mod get_wishes_for_giver;
pub mod list_wishes;
#[cfg(test)]
pub(crate) mod test_support;
pub mod update_wish;

pub use error::WishesError;
