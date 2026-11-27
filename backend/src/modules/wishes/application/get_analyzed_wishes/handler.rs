use crate::modules::text_analysis::application::TextAnalysis;
use crate::modules::text_analysis::domain::{KeywordRepository, UnrecognizedRepository};
use crate::modules::wishes::application::WishesError;
use crate::modules::wishes::application::get_analyzed_wishes::{
    AnalyzedWish, GetAnalyzedWishesQuery,
};
use crate::modules::wishes::domain::WishRepository;

/// Caller obligations (plan 4, gift selection): this handler does no
/// permission check of its own. The caller must first check that the person
/// asking for a gift is, right now, the linked partner of `owner_id` in their
/// current couple, and must never put a wish `body` (or anything that quotes
/// it) into a response: the giver only ever receives a pre-selected gift
/// (spec §6.4, CLAUDE.md §0.3).
pub struct GetAnalyzedWishesHandler<R, K, U> {
    wishes: R,
    text_analysis: TextAnalysis<K, U>,
}

impl<R, K, U> GetAnalyzedWishesHandler<R, K, U>
where
    R: WishRepository,
    K: KeywordRepository,
    U: UnrecognizedRepository,
{
    pub fn new(wishes: R, text_analysis: TextAnalysis<K, U>) -> Self {
        Self {
            wishes,
            text_analysis,
        }
    }

    /// Re-analyses every wish against the current dictionary (P17), oldest
    /// first, and keeps only those with at least one gift: a sentence with no
    /// known gift takes no part in scoring (spec §6.4).
    pub async fn execute(
        &self,
        query: GetAnalyzedWishesQuery,
    ) -> Result<Vec<AnalyzedWish>, WishesError> {
        let mut analyzed = Vec::new();
        for wish in self.wishes.list(query.owner_id).await? {
            let analysis = self.text_analysis.analyze_wish(&wish.body).await?;
            if !analysis.items.is_empty() {
                analyzed.push(AnalyzedWish {
                    wish_id: wish.id,
                    analysis,
                });
            }
        }
        Ok(analyzed)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::modules::text_analysis::application::test_support::{
        FakeKeywords, FakeUnrecognized,
    };
    use crate::modules::text_analysis::domain::{KeywordKind, NewKeyword};
    use crate::modules::wishes::application::test_support::{
        FakeWishes, OWNER, PARTNER, analysis, user,
    };
    use crate::modules::wishes::application::update_wish::{UpdateWishCommand, UpdateWishHandler};

    fn keyword(kind: KeywordKind, phrase: &str, name: Option<&str>, tags: &[&str]) -> NewKeyword {
        let tags: Vec<String> = tags.iter().map(|t| (*t).to_owned()).collect();
        NewKeyword::validate(kind, phrase, name, &tags, None).expect("valid keyword")
    }

    fn dictionary() -> Arc<FakeKeywords> {
        FakeKeywords::with_entries(vec![
            keyword(
                KeywordKind::Gift,
                "nến thơm",
                Some("Nến thơm"),
                &["thư giãn"],
            ),
            keyword(KeywordKind::Gift, "son", Some("Son"), &["làm đẹp"]),
            keyword(KeywordKind::Intensity, "rất muốn", None, &[]),
            keyword(KeywordKind::Negation, "không", None, &[]),
            keyword(KeywordKind::Stopword, "muốn", None, &[]),
        ])
    }

    fn names(wish: &AnalyzedWish) -> Vec<&str> {
        wish.analysis
            .items
            .iter()
            .map(|item| item.gift_name.as_str())
            .collect()
    }

    #[tokio::test]
    async fn analyzed_wishes_skip_sentences_without_gift_and_reflect_edits() {
        let repo = FakeWishes::new();
        let candle = repo.seed(OWNER, "rất muốn nến thơm tầm 300k");
        let trip = repo.seed(OWNER, "một chuyến đi Đà Lạt");
        repo.seed(OWNER, "không muốn son");
        repo.seed(PARTNER, "muốn son");
        let text_analysis = analysis(dictionary(), FakeUnrecognized::new());
        let handler = GetAnalyzedWishesHandler::new(repo.clone(), text_analysis.clone());
        let query = GetAnalyzedWishesQuery { owner_id: OWNER };

        let before = handler.execute(query).await.expect("analyse");
        assert_eq!(before.len(), 1, "{before:?}");
        assert_eq!(before[0].wish_id, candle.id);
        assert_eq!(names(&before[0]), ["Nến thơm"]);
        assert_eq!(before[0].analysis.price_vnd, Some(300_000));
        assert!(before[0].analysis.very_wanted);

        // Editing a wish changes what the next read sees: it is analysed again.
        UpdateWishHandler::new(repo.clone(), text_analysis)
            .execute(UpdateWishCommand {
                actor: user(OWNER),
                id: trip.id,
                body: "muốn son".to_owned(),
            })
            .await
            .expect("update");

        let after = handler.execute(query).await.expect("analyse");
        assert_eq!(
            after.iter().map(|w| w.wish_id).collect::<Vec<_>>(),
            [candle.id, trip.id]
        );
        assert_eq!(names(&after[1]), ["Son"]);
        assert!(!after[1].analysis.very_wanted);
        assert_eq!(after[1].analysis.price_vnd, None);

        let lists: Vec<_> = repo
            .calls()
            .into_iter()
            .filter(|(call, _)| *call == "list")
            .collect();
        assert_eq!(lists, [("list", OWNER), ("list", OWNER)]);
    }

    #[tokio::test]
    async fn no_wishes_means_nothing_to_analyse() {
        let analyzed = GetAnalyzedWishesHandler::new(
            FakeWishes::new(),
            analysis(dictionary(), FakeUnrecognized::new()),
        )
        .execute(GetAnalyzedWishesQuery { owner_id: OWNER })
        .await
        .expect("analyse");
        assert!(analyzed.is_empty());
    }
}
