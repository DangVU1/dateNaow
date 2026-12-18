use std::fmt;

use crate::shared::actor::Actor;

#[derive(Clone)]
pub struct AnswerGiftCommand {
    pub actor: Actor,
    /// The occasion key as sent in the body.
    pub occasion: String,
    /// `chosen`, `self`, `none`, `dismiss` or `ready`.
    pub answer: String,
}

/// Written by hand: neither the key (maybe a birthday) nor the answer
/// reaches a log (P63).
impl fmt::Debug for AnswerGiftCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnswerGiftCommand")
            .field("actor", &self.actor)
            .finish_non_exhaustive()
    }
}
