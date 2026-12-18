use std::fmt;

use crate::modules::gifts::domain::Reason;
use crate::shared::actor::Actor;

#[derive(Clone)]
pub struct SuggestGiftCommand {
    pub actor: Actor,
    /// The occasion key as sent in the body.
    pub occasion: String,
    /// Start again from the best gift ("Gợi ý quà"), instead of the next
    /// one not shown yet ("Gợi ý khác").
    pub restart: bool,
}

/// Written by hand: the key can hold the partner's birthday (P63).
impl fmt::Debug for SuggestGiftCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SuggestGiftCommand")
            .field("actor", &self.actor)
            .field("restart", &self.restart)
            .finish_non_exhaustive()
    }
}

/// What the giver sees of a suggestion (P59): the gift's name, its price
/// range and the main reason. Nothing else of the ranking leaves the
/// application layer.
#[derive(Clone, PartialEq, Eq)]
pub struct GiftSuggestion {
    pub gift_name: String,
    pub price_min_vnd: i64,
    pub price_max_vnd: i64,
    pub reason: Reason,
}

/// Written by hand: gift names, prices and tags never reach a log (P63).
impl fmt::Debug for GiftSuggestion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GiftSuggestion")
            .field("reason", &self.reason.kind)
            .finish_non_exhaustive()
    }
}
