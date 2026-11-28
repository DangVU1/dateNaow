use std::sync::Arc;

use crate::modules::text_analysis::application::TextAnalysisError;
use crate::modules::text_analysis::application::create_keyword::CreateKeywordCommand;
use crate::modules::text_analysis::application::services::DictionaryStore;
use crate::modules::text_analysis::domain::{Keyword, KeywordRepository};

pub struct CreateKeywordHandler<K> {
    keywords: K,
    dictionary: Arc<DictionaryStore<K>>,
}

impl<K: KeywordRepository> CreateKeywordHandler<K> {
    pub fn new(keywords: K, dictionary: Arc<DictionaryStore<K>>) -> Self {
        Self {
            keywords,
            dictionary,
        }
    }

    /// `Forbidden` unless the actor is an admin, `Validation` for invalid
    /// fields, `KeywordExists` for a duplicate kind and phrase. The
    /// repository removes the exact phrase from the unrecognised list in the
    /// same transaction. After a success (or an internal error, when the write
    /// may have committed) the in-memory dictionary is invalidated, so the
    /// next analysis uses the new entry (Review Focus 6).
    pub async fn execute(
        &self,
        command: CreateKeywordCommand,
    ) -> Result<Keyword, TextAnalysisError> {
        command.actor.require_admin()?;
        let keyword = command
            .input
            .validate()
            .map_err(TextAnalysisError::Validation)?;
        let created = self.keywords.create(keyword).await.map_err(Into::into);
        self.dictionary.invalidate_after(created)
    }
}
