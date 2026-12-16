use crate::modules::gifts::application::GiftsError;
use crate::modules::gifts::application::set_gift_idea_hidden::SetGiftIdeaHiddenCommand;
use crate::modules::gifts::domain::{GiftIdea, GiftIdeaRepository};

pub struct SetGiftIdeaHiddenHandler<R> {
    ideas: R,
}

impl<R: GiftIdeaRepository> SetGiftIdeaHiddenHandler<R> {
    pub fn new(ideas: R) -> Self {
        Self { ideas }
    }

    /// `Forbidden` unless the actor is an admin, then `NotFound`. Idempotent:
    /// asking for the state the idea is already in succeeds and changes
    /// nothing (a hidden idea keeps its first hiding time).
    pub async fn execute(&self, command: SetGiftIdeaHiddenCommand) -> Result<GiftIdea, GiftsError> {
        command.actor.require_admin()?;
        Ok(self.ideas.set_hidden(command.id, command.hidden).await?)
    }
}
