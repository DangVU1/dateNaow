use crate::modules::text_analysis::application::TextAnalysisError;
use crate::modules::text_analysis::application::list_keywords::ListKeywordsQuery;
use crate::modules::text_analysis::domain::services::normalize::normalize;
use crate::modules::text_analysis::domain::{
    Keyword, KeywordFilter, KeywordKind, KeywordRepository, MAX_PHRASE_CHARS,
};
use crate::shared::error::FieldErrors;
use crate::shared::pagination::{Page, Paged};

pub struct ListKeywordsHandler<K> {
    keywords: K,
}

impl<K: KeywordRepository> ListKeywordsHandler<K> {
    pub fn new(keywords: K) -> Self {
        Self { keywords }
    }

    /// `Forbidden` unless the actor is an admin. Then `Validation` for an
    /// unknown `kind` (`invalid_choice`), a `q` longer than a phrase can be
    /// (`too_long`), or a bad `page`/`per_page` (`invalid`, `out_of_range`).
    ///
    /// `q` is normalised like a stored phrase (NFC, lower case, punctuation
    /// and extra spaces removed), so `ZZQ  Nến` (also typed in NFD) finds
    /// `zzq nến`. It is compared literally, so `%` and `_` are no wildcards.
    pub async fn execute(
        &self,
        query: ListKeywordsQuery,
    ) -> Result<Paged<Keyword>, TextAnalysisError> {
        query.actor.require_admin()?;

        let mut errors = FieldErrors::new();
        let kind = match query.kind.as_deref() {
            None => None,
            Some(raw) => match raw.parse::<KeywordKind>() {
                Ok(kind) => Some(kind),
                Err(_) => {
                    errors.insert("kind".to_owned(), vec!["invalid_choice".to_owned()]);
                    None
                }
            },
        };
        let prefix = query
            .q
            .as_deref()
            .map(normalize)
            .filter(|prefix| !prefix.is_empty());
        if prefix
            .as_ref()
            .is_some_and(|prefix| prefix.chars().count() > MAX_PHRASE_CHARS)
        {
            errors.insert("q".to_owned(), vec!["too_long".to_owned()]);
        }
        let page = match Page::from_query(query.page.as_deref(), query.per_page.as_deref()) {
            Ok(page) => Some(page),
            Err(page_errors) => {
                errors.extend(page_errors);
                None
            }
        };
        let Some(page) = page.filter(|_| errors.is_empty()) else {
            return Err(TextAnalysisError::Validation(errors));
        };

        let filter = KeywordFilter { kind, prefix };
        let (items, total) = self.keywords.list(&filter, page).await?;
        Ok(Paged::new(items, page, total))
    }
}
