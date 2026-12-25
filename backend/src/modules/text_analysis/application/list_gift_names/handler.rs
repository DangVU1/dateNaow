use crate::modules::text_analysis::application::TextAnalysisError;
use crate::modules::text_analysis::application::list_gift_names::ListGiftNamesQuery;
use crate::modules::text_analysis::domain::KeywordRepository;

pub struct ListGiftNamesHandler<K> {
    keywords: K,
}

impl<K: KeywordRepository> ListGiftNamesHandler<K> {
    pub fn new(keywords: K) -> Self {
        Self { keywords }
    }

    /// `Forbidden` unless the actor is an admin. Every distinct `gift_name`
    /// of the gift keywords, sorted ("son" and "son môi" give one "Son").
    pub async fn execute(
        &self,
        query: ListGiftNamesQuery,
    ) -> Result<Vec<String>, TextAnalysisError> {
        query.actor.require_admin()?;
        Ok(self.keywords.gift_names().await?)
    }
}
