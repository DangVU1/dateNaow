use std::sync::Arc;

use crate::modules::text_analysis::application::TextAnalysisError;
use crate::modules::text_analysis::application::services::DictionaryStore;
use crate::modules::text_analysis::application::update_keyword::UpdateKeywordCommand;
use crate::modules::text_analysis::domain::{Keyword, KeywordRepository};

pub struct UpdateKeywordHandler<K> {
    keywords: K,
    dictionary: Arc<DictionaryStore<K>>,
}

impl<K: KeywordRepository> UpdateKeywordHandler<K> {
    pub fn new(keywords: K, dictionary: Arc<DictionaryStore<K>>) -> Self {
        Self {
            keywords,
            dictionary,
        }
    }

    /// `Forbidden` unless the actor is an admin, then `Validation` (checked
    /// before the lookup), `NotFound` or `KeywordExists`. The repository
    /// removes the new phrase from the unrecognised list in the same
    /// transaction. After a success (or an internal error, when the write
    /// may have committed) the in-memory dictionary is invalidated.
    pub async fn execute(
        &self,
        command: UpdateKeywordCommand,
    ) -> Result<Keyword, TextAnalysisError> {
        command.actor.require_admin()?;
        let keyword = command
            .input
            .validate()
            .map_err(TextAnalysisError::Validation)?;
        let updated = self
            .keywords
            .update(command.id, keyword)
            .await
            .map_err(Into::into);
        self.dictionary.invalidate_after(updated)
    }
}
