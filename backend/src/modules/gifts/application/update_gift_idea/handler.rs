use crate::modules::gifts::application::GiftsError;
use crate::modules::gifts::application::update_gift_idea::UpdateGiftIdeaCommand;
use crate::modules::gifts::domain::{GiftIdea, GiftIdeaRepository};

pub struct UpdateGiftIdeaHandler<R> {
    ideas: R,
}

impl<R: GiftIdeaRepository> UpdateGiftIdeaHandler<R> {
    pub fn new(ideas: R) -> Self {
        Self { ideas }
    }

    /// `Forbidden` unless the actor is an admin, then `Validation` for
    /// invalid fields (checked before the id is looked up), then `NotFound`.
    /// The hidden state stays as it is.
    pub async fn execute(&self, command: UpdateGiftIdeaCommand) -> Result<GiftIdea, GiftsError> {
        command.actor.require_admin()?;
        let fields = command.input.validate().map_err(GiftsError::Validation)?;
        Ok(self.ideas.update(command.id, &fields).await?)
    }
}
