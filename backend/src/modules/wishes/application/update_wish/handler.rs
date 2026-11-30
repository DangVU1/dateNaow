use crate::modules::text_analysis::application::TextAnalysis;
use crate::modules::text_analysis::domain::{KeywordRepository, UnrecognizedRepository};
use crate::modules::wishes::application::WishesError;
use crate::modules::wishes::application::update_wish::UpdateWishCommand;
use crate::modules::wishes::domain::{Wish, WishBody, WishRepository};

pub struct UpdateWishHandler<R, K, U> {
    wishes: R,
    text_analysis: TextAnalysis<K, U>,
}

impl<R, K, U> UpdateWishHandler<R, K, U>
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

    /// `NotFound` when the actor has no wish with this id, whether it does
    /// not exist or belongs to someone else (P23). After a successful save
    /// the unrecognised phrases of the new text are recorded (P17); that step
    /// never fails the request.
    pub async fn execute(&self, command: UpdateWishCommand) -> Result<Wish, WishesError> {
        let body = WishBody::parse(&command.body).map_err(WishesError::Validation)?;
        let owner_id = command.actor.user_id;
        let wish = self
            .wishes
            .update(owner_id, command.id, &body)
            .await?
            .ok_or(WishesError::NotFound)?;
        self.text_analysis
            .record_unrecognized(owner_id, body.as_str())
            .await;
        Ok(wish)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use uuid::Uuid;

    use super::*;
    use crate::modules::text_analysis::application::test_support::{
        FakeKeywords, FakeUnrecognized,
    };
    use crate::modules::wishes::application::delete_wish::{DeleteWishCommand, DeleteWishHandler};
    use crate::modules::wishes::application::test_support::{
        ADMIN, FakeWishes, OWNER, PARTNER, STRANGER, admin, analysis, user,
    };
    use crate::shared::actor::Actor;

    type Handler = UpdateWishHandler<Arc<FakeWishes>, Arc<FakeKeywords>, Arc<FakeUnrecognized>>;

    fn handler(repo: &Arc<FakeWishes>, phrases: &Arc<FakeUnrecognized>) -> Handler {
        UpdateWishHandler::new(
            repo.clone(),
            analysis(FakeKeywords::small(), phrases.clone()),
        )
    }

    fn command(actor: Actor, id: Uuid, body: &str) -> UpdateWishCommand {
        UpdateWishCommand {
            actor,
            id,
            body: body.to_owned(),
        }
    }

    #[tokio::test]
    async fn owner_updates_own_wish() {
        let repo = FakeWishes::new();
        let wish = repo.seed(OWNER, "muốn son");

        let updated = handler(&repo, &FakeUnrecognized::new())
            .execute(command(user(OWNER), wish.id, " muốn \n nến  thơm "))
            .await
            .expect("update");

        assert_eq!(updated.id, wish.id);
        assert_eq!(updated.body, "muốn nến thơm");
        assert_eq!(repo.wishes(), [updated]);
    }

    /// Owner, linked partner, stranger and admin: only the owner may change
    /// or delete a wish; the others get `NotFound` and nothing changes.
    #[tokio::test]
    async fn partner_stranger_and_admin_cannot_update_or_delete_a_wish() {
        for (actor, allowed) in [
            (user(OWNER), true),
            (user(PARTNER), false),
            (user(STRANGER), false),
            (admin(), false),
        ] {
            let repo = FakeWishes::new();
            let phrases = FakeUnrecognized::new();
            let wish = repo.seed(OWNER, "muốn son");

            let updated = handler(&repo, &phrases)
                .execute(command(actor, wish.id, "muốn nến sáp ong"))
                .await;
            let deleted = DeleteWishHandler::new(repo.clone())
                .execute(DeleteWishCommand { actor, id: wish.id })
                .await;

            if allowed {
                assert!(updated.is_ok() && deleted.is_ok(), "owner {actor:?}");
                assert!(repo.wishes().is_empty());
            } else {
                assert!(
                    matches!(updated, Err(WishesError::NotFound))
                        && matches!(deleted, Err(WishesError::NotFound))
                        && repo.wishes() == [wish.clone()]
                        && phrases.calls().is_empty(),
                    "{actor:?}: update {updated:?}, delete {deleted:?}"
                );
            }
            // Every call was made with the actor's own id as owner.
            assert_eq!(
                repo.calls(),
                [("update", actor.user_id), ("delete", actor.user_id)]
            );
        }
        // `admin()` uses ADMIN as its id.
        assert_eq!(admin().user_id, ADMIN);
    }

    #[tokio::test]
    async fn update_records_unrecognized_for_new_text() {
        let repo = FakeWishes::new();
        let phrases = FakeUnrecognized::new();
        let wish = repo.seed(OWNER, "muốn son");

        handler(&repo, &phrases)
            .execute(command(user(OWNER), wish.id, "Mình muốn nến sáp ong"))
            .await
            .expect("update");

        let calls = phrases.calls();
        assert_eq!(calls.len(), 1, "the new text is recorded once");
        assert_eq!(
            calls[0]
                .iter()
                .map(|r| r.phrase.as_str())
                .collect::<Vec<_>>(),
            ["nến sáp ong"]
        );
    }

    #[tokio::test]
    async fn recording_failure_does_not_fail_the_update() {
        let repo = FakeWishes::new();
        let phrases = FakeUnrecognized::new();
        phrases.fail();
        let wish = repo.seed(OWNER, "muốn son");

        let updated = handler(&repo, &phrases)
            .execute(command(user(OWNER), wish.id, "nến sáp ong"))
            .await
            .expect("wish saved even if recording fails");

        assert_eq!(updated.body, "nến sáp ong");
        assert_eq!(repo.wishes(), [updated]);
        assert_eq!(phrases.calls().len(), 1, "recording was tried");
    }

    #[tokio::test]
    async fn invalid_body_is_checked_before_storage() {
        let repo = FakeWishes::new();
        let wish = repo.seed(OWNER, "muốn son");
        let error = handler(&repo, &FakeUnrecognized::new())
            .execute(command(user(OWNER), wish.id, " \u{200B} "))
            .await
            .expect_err("blank");
        let WishesError::Validation(fields) = error else {
            panic!("expected Validation, got {error:?}");
        };
        assert_eq!(fields["body"], ["required"]);
        assert!(repo.calls().is_empty());
    }
}
