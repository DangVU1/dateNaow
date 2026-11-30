use std::sync::Arc;

use crate::modules::text_analysis::application::TextAnalysisError;
use crate::modules::text_analysis::application::delete_keyword::DeleteKeywordCommand;
use crate::modules::text_analysis::application::services::DictionaryStore;
use crate::modules::text_analysis::domain::KeywordRepository;

pub struct DeleteKeywordHandler<K> {
    keywords: K,
    dictionary: Arc<DictionaryStore<K>>,
}

impl<K: KeywordRepository> DeleteKeywordHandler<K> {
    pub fn new(keywords: K, dictionary: Arc<DictionaryStore<K>>) -> Self {
        Self {
            keywords,
            dictionary,
        }
    }

    /// `Forbidden` unless the actor is an admin, `NotFound` when no keyword
    /// has this id. After a success (or an internal error, when the delete
    /// may have committed) the in-memory dictionary is invalidated.
    pub async fn execute(&self, command: DeleteKeywordCommand) -> Result<(), TextAnalysisError> {
        command.actor.require_admin()?;
        let deleted = match self.keywords.delete(command.id).await {
            Ok(true) => Ok(()),
            Ok(false) => Err(TextAnalysisError::NotFound),
            Err(error) => Err(error.into()),
        };
        self.dictionary.invalidate_after(deleted)
    }
}
