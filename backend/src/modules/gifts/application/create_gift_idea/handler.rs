use crate::modules::gifts::application::GiftsError;
use crate::modules::gifts::application::create_gift_idea::CreateGiftIdeaCommand;
use crate::modules::gifts::domain::{GiftIdea, GiftIdeaRepository};

pub struct CreateGiftIdeaHandler<R> {
    ideas: R,
}

impl<R: GiftIdeaRepository> CreateGiftIdeaHandler<R> {
    pub fn new(ideas: R) -> Self {
        Self { ideas }
    }

    /// `Forbidden` unless the actor is an admin, then `Validation` for
    /// invalid fields. The new idea is visible.
    pub async fn execute(&self, command: CreateGiftIdeaCommand) -> Result<GiftIdea, GiftsError> {
        command.actor.require_admin()?;
        let fields = command.input.validate().map_err(GiftsError::Validation)?;
        Ok(self.ideas.create(&fields).await?)
    }
}
