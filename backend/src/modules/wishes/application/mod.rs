//! Wishes application layer: the module's error type and its use cases.
//! Every use case reads the owner id from the actor, never from the client
//! (P23).

pub mod create_wish;
pub mod delete_wish;
pub mod error;
pub mod get_analyzed_wishes;
pub mod list_wishes;
#[cfg(test)]
mod test_support;
pub mod update_wish;

pub use error::WishesError;
