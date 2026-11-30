use crate::modules::text_analysis::application::TextAnalysis;
use crate::modules::text_analysis::domain::{KeywordRepository, UnrecognizedRepository};
use crate::modules::wishes::application::WishesError;
use crate::modules::wishes::application::create_wish::CreateWishCommand;
use crate::modules::wishes::domain::{MAX_WISHES_PER_OWNER, Wish, WishBody, WishRepository};

pub struct CreateWishHandler<R, K, U> {
    wishes: R,
    text_analysis: TextAnalysis<K, U>,
}

impl<R, K, U> CreateWishHandler<R, K, U>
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

    /// `Validation` for an invalid body and `LimitReached` at 100 wishes, both
    /// without storing anything. The wish is stored as written, never
    /// analysed for the response (spec §6.4). Once it is saved, its
    /// unrecognised phrases are recorded (P17); that step never fails the
    /// request.
    pub async fn execute(&self, command: CreateWishCommand) -> Result<Wish, WishesError> {
        let body = WishBody::parse(&command.body).map_err(WishesError::Validation)?;
        let owner_id = command.actor.user_id;
        // Two creates racing at 99 wishes may both pass; accepted (P21).
        if self.wishes.count(owner_id).await? >= MAX_WISHES_PER_OWNER {
            return Err(WishesError::LimitReached);
        }
        let wish = self.wishes.create(owner_id, &body).await?;
        self.text_analysis
            .record_unrecognized(owner_id, body.as_str())
            .await;
        Ok(wish)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::modules::text_analysis::application::test_support::{
        FakeKeywords, FakeUnrecognized,
    };
    use crate::modules::wishes::application::test_support::{
        FakeWishes, OWNER, STRANGER, analysis, user,
    };

    type Handler = CreateWishHandler<Arc<FakeWishes>, Arc<FakeKeywords>, Arc<FakeUnrecognized>>;

    fn handler(repo: &Arc<FakeWishes>, phrases: &Arc<FakeUnrecognized>) -> Handler {
        CreateWishHandler::new(
            repo.clone(),
            analysis(FakeKeywords::small(), phrases.clone()),
        )
    }

    fn command(body: &str) -> CreateWishCommand {
        CreateWishCommand {
            actor: user(OWNER),
            body: body.to_owned(),
        }
    }

    #[tokio::test]
    async fn creates_a_one_line_wish_for_the_actor() {
        let repo = FakeWishes::new();
        let wish = handler(&repo, &FakeUnrecognized::new())
            .execute(command("  muốn \n son  "))
            .await
            .expect("create");
        assert_eq!(wish.owner_id, OWNER);
        assert_eq!(wish.body, "muốn son");
        assert_eq!(repo.wishes(), [wish]);
    }

    #[tokio::test]
    async fn create_at_100_wishes_is_limit_reached() {
        let repo = FakeWishes::new();
        for i in 0..99 {
            repo.seed(OWNER, &format!("mong muốn {i}"));
        }
        let handler = handler(&repo, &FakeUnrecognized::new());
        handler
            .execute(command("mong muốn thứ 100"))
            .await
            .expect("the 100th wish is fine");

        let error = handler
            .execute(command("mong muốn thứ 101"))
            .await
            .expect_err("over the limit");
        assert!(matches!(error, WishesError::LimitReached), "{error:?}");
        assert_eq!(repo.wishes().len(), 100);
    }

    #[tokio::test]
    async fn limit_is_counted_per_owner() {
        let repo = FakeWishes::new();
        for i in 0..100 {
            repo.seed(STRANGER, &format!("mong muốn {i}"));
        }
        let wish = handler(&repo, &FakeUnrecognized::new())
            .execute(command("mong muốn đầu tiên"))
            .await
            .expect("someone else's 100 wishes do not count");
        assert_eq!(wish.owner_id, OWNER);
        assert_eq!(repo.calls()[0], ("count", OWNER));
    }

    #[tokio::test]
    async fn invalid_body_is_validation_and_not_stored() {
        let repo = FakeWishes::new();
        let error = handler(&repo, &FakeUnrecognized::new())
            .execute(command(&"a".repeat(201)))
            .await
            .expect_err("too long");
        let WishesError::Validation(fields) = error else {
            panic!("expected Validation, got {error:?}");
        };
        assert_eq!(fields["body"], ["too_long"]);
        assert!(repo.calls().is_empty());
    }

    #[tokio::test]
    async fn create_records_unrecognized_after_saving() {
        let repo = FakeWishes::new();
        let phrases = FakeUnrecognized::new();
        handler(&repo, &phrases)
            .execute(command("Mình muốn nến sáp ong"))
            .await
            .expect("create");
        let calls = phrases.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0][0].phrase, "nến sáp ong");

        // A failed save records nothing.
        let failing = FakeWishes::new();
        failing.fail_writes();
        let phrases = FakeUnrecognized::new();
        let error = handler(&failing, &phrases)
            .execute(command("Mình muốn nến sáp ong"))
            .await
            .expect_err("save fails");
        assert!(matches!(error, WishesError::Internal(_)), "{error:?}");
        assert!(phrases.calls().is_empty());
    }

    #[tokio::test]
    async fn recording_failure_does_not_fail_the_create() {
        let repo = FakeWishes::new();
        let phrases = FakeUnrecognized::new();
        phrases.fail();
        handler(&repo, &phrases)
            .execute(command("nến sáp ong"))
            .await
            .expect("wish saved even if recording fails");
        assert_eq!(repo.wishes().len(), 1);
        assert_eq!(phrases.calls().len(), 1, "recording was tried");
    }
}
