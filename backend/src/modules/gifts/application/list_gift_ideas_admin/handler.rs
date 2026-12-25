use crate::modules::gifts::application::list_gift_ideas_admin::ListGiftIdeasAdminQuery;
use crate::modules::gifts::application::{GiftsError, filters};
use crate::modules::gifts::domain::{GiftIdea, GiftIdeaRepository};
use crate::shared::error::FieldErrors;
use crate::shared::pagination::Paged;

pub struct ListGiftIdeasAdminHandler<R> {
    ideas: R,
}

impl<R: GiftIdeaRepository> ListGiftIdeasAdminHandler<R> {
    pub fn new(ideas: R) -> Self {
        Self { ideas }
    }

    /// `Forbidden` unless the actor is an admin. Then `Validation` for a bad
    /// `q` (`invalid`, `too_long`), `hidden` (`invalid_choice`) or
    /// `page`/`per_page` (`invalid`, `out_of_range`), every bad field at
    /// once. Ordered by name; `q` finds names without accents, case or
    /// punctuation (`nen thom` finds `Nến thơm`).
    pub async fn execute(
        &self,
        query: ListGiftIdeasAdminQuery,
    ) -> Result<Paged<GiftIdea>, GiftsError> {
        query.actor.require_admin()?;

        let mut errors = FieldErrors::new();
        let search = filters::search(query.q.as_deref(), &mut errors);
        let hidden = filters::hidden(query.hidden.as_deref(), &mut errors);
        let page = filters::page(
            query.page.as_deref(),
            query.per_page.as_deref(),
            &mut errors,
        );
        let Some(page) = page.filter(|_| errors.is_empty()) else {
            return Err(GiftsError::Validation(errors));
        };

        let (items, total) = self
            .ideas
            .list_admin(search.as_deref(), hidden, page)
            .await?;
        Ok(Paged::new(items, page, total))
    }
}
