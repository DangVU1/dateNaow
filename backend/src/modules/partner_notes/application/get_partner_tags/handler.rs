use crate::modules::partner_notes::application::PartnerNotesError;
use crate::modules::partner_notes::application::get_partner_tags::{
    GetPartnerTagsQuery, PartnerTags,
};
use crate::modules::partner_notes::domain::PartnerNoteRepository;
use crate::modules::text_analysis::application::TextAnalysis;
use crate::modules::text_analysis::domain::{KeywordRepository, UnrecognizedRepository};

pub struct GetPartnerTagsHandler<R, K, U> {
    notes: R,
    text_analysis: TextAnalysis<K, U>,
}

impl<R, K, U> GetPartnerTagsHandler<R, K, U>
where
    R: PartnerNoteRepository,
    K: KeywordRepository,
    U: UnrecognizedRepository,
{
    pub fn new(notes: R, text_analysis: TextAnalysis<K, U>) -> Self {
        Self {
            notes,
            text_analysis,
        }
    }

    /// Re-analyses every note against the current dictionary (P17).
    pub async fn execute(
        &self,
        query: GetPartnerTagsQuery,
    ) -> Result<PartnerTags, PartnerNotesError> {
        let mut tags = PartnerTags::default();
        for note in self.notes.list(query.author_id).await? {
            let analysis = self.text_analysis.analyze_note(&note.body).await?;
            tags.liked.extend(analysis.liked_tags);
            tags.disliked.extend(analysis.disliked_tags);
        }
        let disliked = &tags.disliked;
        tags.liked.retain(|tag| !disliked.contains(tag));
        Ok(tags)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::modules::partner_notes::application::test_support::{
        FakeNotes, OWNER, PARTNER, analysis,
    };
    use crate::modules::text_analysis::application::test_support::{
        FakeKeywords, FakeUnrecognized,
    };
    use crate::modules::text_analysis::domain::{KeywordKind, NewKeyword};

    fn keyword(kind: KeywordKind, phrase: &str, name: Option<&str>, tags: &[&str]) -> NewKeyword {
        let tags: Vec<String> = tags.iter().map(|t| (*t).to_owned()).collect();
        NewKeyword::validate(kind, phrase, name, &tags, None).expect("valid keyword")
    }

    fn dictionary() -> std::sync::Arc<FakeKeywords> {
        FakeKeywords::with_entries(vec![
            keyword(
                KeywordKind::Gift,
                "nến thơm",
                Some("Nến thơm"),
                &["thư giãn", "trang trí"],
            ),
            keyword(KeywordKind::Gift, "son", Some("Son"), &["làm đẹp"]),
            keyword(KeywordKind::Context, "đồ ngọt", None, &["đồ ngọt"]),
            keyword(KeywordKind::Context, "đồ cay", None, &["đồ cay"]),
            keyword(KeywordKind::Negation, "ghét", None, &[]),
            keyword(KeywordKind::Stopword, "thích", None, &[]),
        ])
    }

    fn set(tags: &[&str]) -> BTreeSet<String> {
        tags.iter().map(|t| (*t).to_owned()).collect()
    }

    #[tokio::test]
    async fn get_partner_tags_merges_all_notes() {
        let repo = FakeNotes::new();
        repo.seed(OWNER, "thích nến thơm");
        repo.seed(OWNER, "thích đồ ngọt, ghét đồ cay");
        repo.seed(OWNER, "ghét son");
        // Liked in one note, disliked in another: disliked wins.
        repo.seed(OWNER, "ghét nến thơm cháy khét");
        repo.seed(PARTNER, "thích son");

        let tags = GetPartnerTagsHandler::new(
            repo.clone(),
            analysis(dictionary(), FakeUnrecognized::new()),
        )
        .execute(GetPartnerTagsQuery { author_id: OWNER })
        .await
        .expect("tags");

        assert_eq!(tags.liked, set(&["đồ ngọt"]));
        assert_eq!(
            tags.disliked,
            set(&["làm đẹp", "thư giãn", "trang trí", "đồ cay"])
        );
        assert_eq!(repo.calls(), [("list", OWNER)]);
    }

    #[tokio::test]
    async fn no_notes_means_no_tags() {
        let tags = GetPartnerTagsHandler::new(
            FakeNotes::new(),
            analysis(dictionary(), FakeUnrecognized::new()),
        )
        .execute(GetPartnerTagsQuery { author_id: OWNER })
        .await
        .expect("tags");
        assert_eq!(tags, PartnerTags::default());
    }
}
