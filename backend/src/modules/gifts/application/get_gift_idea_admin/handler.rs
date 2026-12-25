use crate::modules::gifts::application::GiftsError;
use crate::modules::gifts::application::get_gift_idea_admin::GetGiftIdeaAdminQuery;
use crate::modules::gifts::domain::{GiftIdea, GiftIdeaRepository};

pub struct GetGiftIdeaAdminHandler<R> {
    ideas: R,
}

impl<R: GiftIdeaRepository> GetGiftIdeaAdminHandler<R> {
    pub fn new(ideas: R) -> Self {
        Self { ideas }
    }

    /// `Forbidden` unless the actor is an admin, then `NotFound`.
    pub async fn execute(&self, query: GetGiftIdeaAdminQuery) -> Result<GiftIdea, GiftsError> {
        query.actor.require_admin()?;
        self.ideas.get(query.id).await?.ok_or(GiftsError::NotFound)
    }
}
