use crate::modules::text_analysis::application::TextAnalysisError;
use crate::modules::text_analysis::application::list_unrecognized::ListUnrecognizedQuery;
use crate::modules::text_analysis::domain::{UnrecognizedEntry, UnrecognizedRepository};
use crate::shared::pagination::{Page, Paged};

pub struct ListUnrecognizedHandler<U> {
    phrases: U,
}

impl<U: UnrecognizedRepository> ListUnrecognizedHandler<U> {
    pub fn new(phrases: U) -> Self {
        Self { phrases }
    }

    /// `Forbidden` unless the actor is an admin, then `Validation` for a bad
    /// `page`/`per_page`. Entries carry only the phrase and how many users
    /// wrote it, never a sentence or a user.
    pub async fn execute(
        &self,
        query: ListUnrecognizedQuery,
    ) -> Result<Paged<UnrecognizedEntry>, TextAnalysisError> {
        query.actor.require_admin()?;
        let page = Page::from_query(query.page.as_deref(), query.per_page.as_deref())
            .map_err(TextAnalysisError::Validation)?;
        let (items, total) = self.phrases.list_visible(page).await?;
        Ok(Paged::new(items, page, total))
    }
}
