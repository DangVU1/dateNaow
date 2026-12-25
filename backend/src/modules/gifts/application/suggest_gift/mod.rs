//! Use case: the next gift suggestion for an occasion (spec §7.4, P52-P54,
//! P59). Wishes are read only through `GetWishesForGiverHandler` with the
//! actor as the giver (the link check is in that use case), tags only from
//! the actor's own notes. Only the gift name, price and reason leave this
//! use case: never a wish id, an idea id, the source or the score.

mod command;
mod handler;

pub use command::{GiftSuggestion, SuggestGiftCommand};
pub use handler::SuggestGiftHandler;
