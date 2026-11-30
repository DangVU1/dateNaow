use crate::modules::partner_notes::application::PartnerNotesError;
use crate::modules::partner_notes::application::create_partner_note::CreatePartnerNoteCommand;
use crate::modules::partner_notes::domain::{
    MAX_NOTES_PER_AUTHOR, NoteBody, PartnerNote, PartnerNoteRepository,
};
use crate::modules::text_analysis::application::TextAnalysis;
use crate::modules::text_analysis::domain::{KeywordRepository, UnrecognizedRepository};

pub struct CreatePartnerNoteHandler<R, K, U> {
    notes: R,
    text_analysis: TextAnalysis<K, U>,
}

impl<R, K, U> CreatePartnerNoteHandler<R, K, U>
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

    /// `Validation` for an invalid body and `LimitReached` at 100 notes, both
    /// without storing anything. Once the note is saved, its unrecognised
    /// phrases are recorded (P17); that step never fails the request.
    pub async fn execute(
        &self,
        command: CreatePartnerNoteCommand,
    ) -> Result<PartnerNote, PartnerNotesError> {
        let body = NoteBody::parse(&command.body).map_err(PartnerNotesError::Validation)?;
        let author_id = command.actor.user_id;
        // Two creates racing at 99 notes may both pass; accepted (P21).
        if self.notes.count(author_id).await? >= MAX_NOTES_PER_AUTHOR {
            return Err(PartnerNotesError::LimitReached);
        }
        let note = self.notes.create(author_id, &body).await?;
        self.text_analysis
            .record_unrecognized(author_id, body.as_str())
            .await;
        Ok(note)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::modules::partner_notes::application::test_support::{
        FakeAnalysis, FakeNotes, OWNER, STRANGER, analysis, user,
    };
    use crate::modules::text_analysis::application::test_support::{
        FakeKeywords, FakeUnrecognized,
    };

    fn handler(
        repo: &Arc<FakeNotes>,
        phrases: &Arc<FakeUnrecognized>,
    ) -> CreatePartnerNoteHandler<Arc<FakeNotes>, Arc<FakeKeywords>, Arc<FakeUnrecognized>> {
        let text_analysis: FakeAnalysis = analysis(FakeKeywords::small(), phrases.clone());
        CreatePartnerNoteHandler::new(repo.clone(), text_analysis)
    }

    fn command(body: &str) -> CreatePartnerNoteCommand {
        CreatePartnerNoteCommand {
            actor: user(OWNER),
            body: body.to_owned(),
        }
    }

    #[tokio::test]
    async fn creates_a_normalised_note_for_the_actor() {
        let repo = FakeNotes::new();
        let note = handler(&repo, &FakeUnrecognized::new())
            .execute(command("  Thích \n son  "))
            .await
            .expect("create");
        assert_eq!(note.author_id, OWNER);
        assert_eq!(note.body, "Thích son");
        assert_eq!(repo.notes(), [note]);
    }

    #[tokio::test]
    async fn create_at_100_notes_is_limit_reached() {
        let repo = FakeNotes::new();
        for i in 0..99 {
            repo.seed(OWNER, &format!("ghi chú {i}"));
        }
        let handler = handler(&repo, &FakeUnrecognized::new());
        handler
            .execute(command("ghi chú thứ 100"))
            .await
            .expect("the 100th note is fine");

        let error = handler
            .execute(command("ghi chú thứ 101"))
            .await
            .expect_err("over the limit");
        assert!(
            matches!(error, PartnerNotesError::LimitReached),
            "{error:?}"
        );
        assert_eq!(repo.notes().len(), 100);
    }

    #[tokio::test]
    async fn limit_is_counted_per_author() {
        let repo = FakeNotes::new();
        for i in 0..100 {
            repo.seed(STRANGER, &format!("ghi chú {i}"));
        }
        let note = handler(&repo, &FakeUnrecognized::new())
            .execute(command("ghi chú đầu tiên"))
            .await
            .expect("someone else's 100 notes do not count");
        assert_eq!(note.author_id, OWNER);
        assert_eq!(repo.calls()[0], ("count", OWNER));
    }

    #[tokio::test]
    async fn invalid_body_is_validation_and_not_stored() {
        let repo = FakeNotes::new();
        let error = handler(&repo, &FakeUnrecognized::new())
            .execute(command(" \n "))
            .await
            .expect_err("blank");
        let PartnerNotesError::Validation(fields) = error else {
            panic!("expected Validation, got {error:?}");
        };
        assert_eq!(fields["body"], ["required"]);
        assert!(repo.calls().is_empty());
    }

    #[tokio::test]
    async fn create_records_unrecognized_after_saving() {
        let repo = FakeNotes::new();
        let phrases = FakeUnrecognized::new();
        handler(&repo, &phrases)
            .execute(command("Mình muốn nến sáp ong"))
            .await
            .expect("create");
        let calls = phrases.calls();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0][0].phrase, "nến sáp ong");

        // A failed save records nothing.
        let failing = FakeNotes::new();
        failing.fail_writes();
        let phrases = FakeUnrecognized::new();
        let error = handler(&failing, &phrases)
            .execute(command("Mình muốn nến sáp ong"))
            .await
            .expect_err("save fails");
        assert!(matches!(error, PartnerNotesError::Internal(_)), "{error:?}");
        assert!(phrases.calls().is_empty());
    }

    #[tokio::test]
    async fn recording_failure_does_not_fail_the_create() {
        let repo = FakeNotes::new();
        let phrases = FakeUnrecognized::new();
        phrases.fail();
        handler(&repo, &phrases)
            .execute(command("nến sáp ong"))
            .await
            .expect("note saved even if recording fails");
        assert_eq!(repo.notes().len(), 1);
        assert_eq!(phrases.calls().len(), 1);
    }
}
