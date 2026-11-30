use crate::modules::partner_notes::application::PartnerNotesError;
use crate::modules::partner_notes::application::update_partner_note::UpdatePartnerNoteCommand;
use crate::modules::partner_notes::domain::{NoteBody, PartnerNote, PartnerNoteRepository};
use crate::modules::text_analysis::application::TextAnalysis;
use crate::modules::text_analysis::domain::{KeywordRepository, UnrecognizedRepository};

pub struct UpdatePartnerNoteHandler<R, K, U> {
    notes: R,
    text_analysis: TextAnalysis<K, U>,
}

impl<R, K, U> UpdatePartnerNoteHandler<R, K, U>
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

    /// `NotFound` when the actor has no note with this id, whether it does
    /// not exist or belongs to someone else (P23). After a successful save
    /// the unrecognised phrases of the new text are recorded (P17); that step
    /// never fails the request.
    pub async fn execute(
        &self,
        command: UpdatePartnerNoteCommand,
    ) -> Result<PartnerNote, PartnerNotesError> {
        let body = NoteBody::parse(&command.body).map_err(PartnerNotesError::Validation)?;
        let author_id = command.actor.user_id;
        let note = self
            .notes
            .update(author_id, command.id, &body)
            .await?
            .ok_or(PartnerNotesError::NotFound)?;
        self.text_analysis
            .record_unrecognized(author_id, body.as_str())
            .await;
        Ok(note)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use uuid::Uuid;

    use super::*;
    use crate::modules::partner_notes::application::test_support::{
        FakeNotes, OWNER, PARTNER, analysis, user,
    };
    use crate::modules::text_analysis::application::test_support::{
        FakeKeywords, FakeUnrecognized,
    };
    use crate::shared::actor::Actor;

    type Handler =
        UpdatePartnerNoteHandler<Arc<FakeNotes>, Arc<FakeKeywords>, Arc<FakeUnrecognized>>;

    fn handler(repo: &Arc<FakeNotes>, phrases: &Arc<FakeUnrecognized>) -> Handler {
        UpdatePartnerNoteHandler::new(
            repo.clone(),
            analysis(FakeKeywords::small(), phrases.clone()),
        )
    }

    fn command(actor: Actor, id: Uuid, body: &str) -> UpdatePartnerNoteCommand {
        UpdatePartnerNoteCommand {
            actor,
            id,
            body: body.to_owned(),
        }
    }

    #[tokio::test]
    async fn owner_updates_own_note() {
        let repo = FakeNotes::new();
        let phrases = FakeUnrecognized::new();
        let note = repo.seed(OWNER, "Thích son");

        let updated = handler(&repo, &phrases)
            .execute(command(user(OWNER), note.id, " Mình  muốn nến sáp ong "))
            .await
            .expect("update");

        assert_eq!(updated.id, note.id);
        assert_eq!(updated.body, "Mình muốn nến sáp ong");
        assert_eq!(repo.notes(), [updated]);
        assert_eq!(phrases.calls().len(), 1, "the new text is recorded");
    }

    #[tokio::test]
    async fn partner_update_is_not_found_and_repo_untouched() {
        let repo = FakeNotes::new();
        let phrases = FakeUnrecognized::new();
        let note = repo.seed(OWNER, "Thích son");

        let error = handler(&repo, &phrases)
            .execute(command(user(PARTNER), note.id, "đã bị sửa nến sáp ong"))
            .await
            .expect_err("not the author");

        assert!(matches!(error, PartnerNotesError::NotFound), "{error:?}");
        assert_eq!(repo.notes(), [note], "the owner's note is unchanged");
        assert_eq!(repo.calls(), [("update", PARTNER)]);
        assert!(phrases.calls().is_empty(), "nothing recorded");
    }

    #[tokio::test]
    async fn recording_failure_does_not_fail_the_update() {
        let repo = FakeNotes::new();
        let phrases = FakeUnrecognized::new();
        phrases.fail();
        let note = repo.seed(OWNER, "Thích son");

        let updated = handler(&repo, &phrases)
            .execute(command(user(OWNER), note.id, "nến sáp ong"))
            .await
            .expect("note saved even if recording fails");

        assert_eq!(updated.body, "nến sáp ong");
        assert_eq!(repo.notes(), [updated]);
        assert_eq!(phrases.calls().len(), 1, "recording was tried");
    }

    #[tokio::test]
    async fn invalid_body_is_checked_before_storage() {
        let repo = FakeNotes::new();
        let note = repo.seed(OWNER, "Thích son");
        let error = handler(&repo, &FakeUnrecognized::new())
            .execute(command(user(OWNER), note.id, &"a".repeat(501)))
            .await
            .expect_err("too long");
        let PartnerNotesError::Validation(fields) = error else {
            panic!("expected Validation, got {error:?}");
        };
        assert_eq!(fields["body"], ["too_long"]);
        assert!(repo.calls().is_empty());
    }
}
