use crate::modules::couples::domain::CoupleRepository;
use crate::modules::text_analysis::application::TextAnalysis;
use crate::modules::text_analysis::domain::{KeywordRepository, UnrecognizedRepository};
use crate::modules::wishes::application::WishesError;
use crate::modules::wishes::application::get_wishes_for_giver::{
    AnalyzedWish, GetWishesForGiverQuery,
};
use crate::modules::wishes::domain::WishRepository;

/// Reads the wishes of the giver's partner, and only while the two are
/// linked: the use case checks the link itself (plan 4 Global Constraints),
/// so a stranger, a former partner after unlinking, or the owner asking for
/// their own wishes always get an empty list.
///
/// Duties of every caller (spec §6.4, §7.4, CLAUDE.md §0.3):
/// - `giver_id` always comes from the authenticated actor's token;
/// - nothing quoted from a wish ever goes into a response: the result holds
///   no wish text, only the analysis, and the giver only ever receives a
///   pre-selected gift;
/// - `wish_id` never leaves the `gifts` application layer (it is used only
///   for the internal "already suggested" history).
///
/// The link check and the wish read are two separate reads, not one
/// transaction: a giver whose partner unlinks at that very moment may get
/// the analysis once more. Accepted (plan 4 Task 4 review): no wish text is
/// ever in the result, and the next read sees the unlink.
pub struct GetWishesForGiverHandler<R, K, U, C> {
    wishes: R,
    text_analysis: TextAnalysis<K, U>,
    couples: C,
}

impl<R, K, U, C> GetWishesForGiverHandler<R, K, U, C>
where
    R: WishRepository,
    K: KeywordRepository,
    U: UnrecognizedRepository,
    C: CoupleRepository,
{
    pub fn new(wishes: R, text_analysis: TextAnalysis<K, U>, couples: C) -> Self {
        Self {
            wishes,
            text_analysis,
            couples,
        }
    }

    /// No active couple: nothing. Otherwise re-analyses every wish of the
    /// partner against the current dictionary (P17), oldest first, and keeps
    /// only those with at least one gift: a sentence with no known gift
    /// takes no part in scoring (spec §6.4).
    pub async fn execute(
        &self,
        query: GetWishesForGiverQuery,
    ) -> Result<Vec<AnalyzedWish>, WishesError> {
        let Some((_couple_id, partner_id)) = self.couples.partner_of(query.giver_id).await? else {
            return Ok(Vec::new());
        };
        let mut analyzed = Vec::new();
        for wish in self.wishes.list(partner_id).await? {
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

    use uuid::Uuid;

    use super::*;
    use crate::modules::couples::application::test_support::{
        Call, FakeCouples, an_with_bo, bo_with_an,
    };
    use crate::modules::text_analysis::application::test_support::{
        FakeKeywords, FakeUnrecognized,
    };
    use crate::modules::text_analysis::domain::{KeywordKind, NewKeyword};
    use crate::modules::wishes::application::test_support::{
        FakeAnalysis, FakeWishes, OWNER, PARTNER, STRANGER, analysis, user,
    };
    use crate::modules::wishes::application::update_wish::{UpdateWishCommand, UpdateWishHandler};

    /// The giver: `PARTNER`, linked with `OWNER` (the couples fake's Bo and
    /// An share these ids).
    const GIVER: Uuid = PARTNER;

    type Handler = GetWishesForGiverHandler<
        Arc<FakeWishes>,
        Arc<FakeKeywords>,
        Arc<FakeUnrecognized>,
        Arc<FakeCouples>,
    >;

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

    fn text_analysis() -> FakeAnalysis {
        analysis(dictionary(), FakeUnrecognized::new())
    }

    /// The couples fake answers for one point of view: the giver linked
    /// with the owner.
    fn giver_linked() -> Arc<FakeCouples> {
        let view = bo_with_an();
        assert_eq!(view.partner_id, OWNER);
        FakeCouples::linked(view)
    }

    fn handler(wishes: &Arc<FakeWishes>, couples: &Arc<FakeCouples>) -> Handler {
        GetWishesForGiverHandler::new(wishes.clone(), text_analysis(), couples.clone())
    }

    fn query(giver_id: Uuid) -> GetWishesForGiverQuery {
        GetWishesForGiverQuery { giver_id }
    }

    fn names(wish: &AnalyzedWish) -> Vec<&str> {
        wish.analysis
            .items
            .iter()
            .map(|item| item.gift_name.as_str())
            .collect()
    }

    fn lists(repo: &FakeWishes) -> Vec<Uuid> {
        repo.calls()
            .into_iter()
            .filter(|(call, _)| *call == "list")
            .map(|(_, owner)| owner)
            .collect()
    }

    #[tokio::test]
    async fn giver_gets_linked_partners_analyzed_wishes_only() {
        let repo = FakeWishes::new();
        let candle = repo.seed(OWNER, "rất muốn nến thơm tầm 300k");
        let lipstick = repo.seed(OWNER, "muốn son");
        repo.seed(GIVER, "rất muốn nến thơm");
        repo.seed(STRANGER, "muốn son");
        let couples = giver_linked();

        let analyzed = handler(&repo, &couples)
            .execute(query(GIVER))
            .await
            .expect("analyse");

        assert_eq!(
            analyzed.iter().map(|w| w.wish_id).collect::<Vec<_>>(),
            [candle.id, lipstick.id],
            "the partner's wishes, oldest first, nobody else's"
        );
        assert_eq!(couples.calls(), [Call::PartnerOf(GIVER)]);
        assert_eq!(lists(&repo), [OWNER]);
    }

    #[tokio::test]
    async fn owner_stranger_and_unlinked_giver_get_nothing() {
        let repo = FakeWishes::new();
        repo.seed(OWNER, "rất muốn nến thơm tầm 300k");
        repo.seed(OWNER, "muốn son");

        // The owner, linked with the giver (who has no wishes): the owner's
        // own wishes are never returned to the owner.
        let owner_view = an_with_bo();
        assert_eq!(owner_view.partner_id, GIVER);
        let owner_couples = FakeCouples::linked(owner_view);
        let owner = handler(&repo, &owner_couples)
            .execute(query(OWNER))
            .await
            .expect("analyse");
        assert!(owner.is_empty(), "{owner:?}");
        assert_eq!(owner_couples.calls(), [Call::PartnerOf(OWNER)]);
        assert_eq!(lists(&repo), [GIVER], "only the giver's partner is read");

        // A stranger is in no couple: no wish is even read.
        let stranger_couples = FakeCouples::new();
        let stranger = handler(&repo, &stranger_couples)
            .execute(query(STRANGER))
            .await
            .expect("analyse");
        assert!(stranger.is_empty(), "{stranger:?}");
        assert_eq!(stranger_couples.calls(), [Call::PartnerOf(STRANGER)]);

        // The giver reads the wishes while linked, and nothing after the
        // couple has ended.
        let couples = giver_linked();
        let handler = handler(&repo, &couples);
        assert_eq!(
            handler.execute(query(GIVER)).await.expect("analyse").len(),
            2
        );
        couples.set_couple(None);
        let unlinked = handler.execute(query(GIVER)).await.expect("analyse");
        assert!(unlinked.is_empty(), "{unlinked:?}");
        assert_eq!(
            lists(&repo),
            [GIVER, OWNER],
            "no read after unlinking, and never the stranger's"
        );
    }

    #[tokio::test]
    async fn analysis_has_no_wish_text() {
        let repo = FakeWishes::new();
        let sentence = "CANARYGIFTWISH rất muốn nến thơm 300k";
        repo.seed(OWNER, sentence);

        let analyzed = handler(&repo, &giver_linked())
            .execute(query(GIVER))
            .await
            .expect("analyse");

        assert_eq!(analyzed.len(), 1);
        assert_eq!(names(&analyzed[0]), ["Nến thơm"]);
        let debug = format!("{analyzed:?}").to_lowercase();
        assert!(!debug.contains("canarygiftwish"), "{debug}");
        assert!(!debug.contains("rất muốn"), "{debug}");
        assert!(!debug.contains(&sentence.to_lowercase()), "{debug}");
    }

    #[tokio::test]
    async fn analyzed_wishes_skip_sentences_without_gift_and_reflect_edits() {
        let repo = FakeWishes::new();
        let candle = repo.seed(OWNER, "rất muốn nến thơm tầm 300k");
        let trip = repo.seed(OWNER, "một chuyến đi Đà Lạt");
        repo.seed(OWNER, "không muốn son");
        repo.seed(GIVER, "muốn son");
        let text_analysis = text_analysis();
        let couples = giver_linked();
        let handler =
            GetWishesForGiverHandler::new(repo.clone(), text_analysis.clone(), couples.clone());

        let before = handler.execute(query(GIVER)).await.expect("analyse");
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

        let after = handler.execute(query(GIVER)).await.expect("analyse");
        assert_eq!(
            after.iter().map(|w| w.wish_id).collect::<Vec<_>>(),
            [candle.id, trip.id]
        );
        assert_eq!(names(&after[1]), ["Son"]);
        assert!(!after[1].analysis.very_wanted);
        assert_eq!(after[1].analysis.price_vnd, None);

        assert_eq!(lists(&repo), [OWNER, OWNER]);
    }

    #[tokio::test]
    async fn no_wishes_means_nothing_to_analyse() {
        let analyzed = handler(&FakeWishes::new(), &giver_linked())
            .execute(query(GIVER))
            .await
            .expect("analyse");
        assert!(analyzed.is_empty());
    }
}
