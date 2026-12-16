use crate::modules::gifts::application::GiftsError;
use crate::modules::gifts::application::list_gift_types::ListGiftTypesQuery;
use crate::modules::text_analysis::application::list_gift_names::{
    ListGiftNamesHandler, ListGiftNamesQuery,
};
use crate::modules::text_analysis::domain::KeywordRepository;

pub struct ListGiftTypesHandler<K> {
    gift_names: ListGiftNamesHandler<K>,
}

impl<K: KeywordRepository> ListGiftTypesHandler<K> {
    pub fn new(keywords: K) -> Self {
        Self {
            gift_names: ListGiftNamesHandler::new(keywords),
        }
    }

    /// `Forbidden` unless the actor is an admin (checked here first, and
    /// again by the dictionary use case). The distinct dictionary gift
    /// names, sorted.
    pub async fn execute(&self, query: ListGiftTypesQuery) -> Result<Vec<String>, GiftsError> {
        query.actor.require_admin()?;
        Ok(self
            .gift_names
            .execute(ListGiftNamesQuery { actor: query.actor })
            .await?)
    }
}
