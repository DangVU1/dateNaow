use crate::modules::couples::application::CouplesError;
use crate::modules::couples::application::answer_note_prompt::AnswerNotePromptCommand;
use crate::modules::couples::domain::{CoupleRepository, NotePromptKind};

pub struct AnswerNotePromptHandler<R> {
    couples: R,
}

impl<R: CoupleRepository> AnswerNotePromptHandler<R> {
    pub fn new(couples: R) -> Self {
        Self { couples }
    }

    /// `refresh` + `accept` deletes the prompt and the actor's own notes,
    /// birthday and wishes in one transaction; any other answer deletes only
    /// the prompt. `NoPendingPrompt` when the actor has no such prompt
    /// pending: then nothing is deleted, so data is never wiped unasked.
    pub async fn execute(&self, command: AnswerNotePromptCommand) -> Result<(), CouplesError> {
        let user_id = command.actor.user_id;
        let answered = match (command.kind, command.accept) {
            (NotePromptKind::Refresh, true) => self.couples.refresh_notes(user_id).await?,
            (kind, _) => self.couples.delete_prompt(user_id, kind).await?,
        };
        if answered {
            Ok(())
        } else {
            Err(CouplesError::NoPendingPrompt)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::couples::application::test_support::{AN, BO, Call, FakeCouples, user};

    fn answer(kind: NotePromptKind, accept: bool) -> AnswerNotePromptCommand {
        AnswerNotePromptCommand {
            actor: user(AN),
            kind,
            accept,
        }
    }

    #[tokio::test]
    async fn refresh_accept_deletes_only_the_answering_users_data() {
        let repo = FakeCouples::new();
        repo.add_prompt(AN, NotePromptKind::Refresh);
        repo.add_prompt(BO, NotePromptKind::Refresh);
        let handler = AnswerNotePromptHandler::new(repo.clone());

        handler
            .execute(answer(NotePromptKind::Refresh, true))
            .await
            .expect("answer");

        assert_eq!(repo.calls(), [Call::RefreshNotes(AN)]);
        assert_eq!(repo.wiped(), [AN]);
        // Bo's own question still waits for Bo.
        assert_eq!(repo.prompts(), [(BO, NotePromptKind::Refresh)]);
    }

    #[tokio::test]
    async fn answering_without_pending_prompt_is_not_found_and_deletes_nothing() {
        let repo = FakeCouples::new();
        // Bo's prompt is not An's to answer.
        repo.add_prompt(BO, NotePromptKind::Refresh);
        repo.add_prompt(BO, NotePromptKind::Update);
        let handler = AnswerNotePromptHandler::new(repo.clone());

        for (kind, accept) in [
            (NotePromptKind::Refresh, true),
            (NotePromptKind::Refresh, false),
            (NotePromptKind::Update, true),
            (NotePromptKind::Update, false),
        ] {
            let error = handler
                .execute(answer(kind, accept))
                .await
                .expect_err("nothing pending");
            assert!(
                matches!(error, CouplesError::NoPendingPrompt),
                "{kind} {accept}: {error:?}"
            );
        }

        assert!(repo.wiped().is_empty());
        assert_eq!(
            repo.prompts(),
            [(BO, NotePromptKind::Refresh), (BO, NotePromptKind::Update)]
        );
    }

    #[tokio::test]
    async fn other_answers_only_delete_the_prompt() {
        for (kind, accept) in [
            (NotePromptKind::Refresh, false),
            (NotePromptKind::Update, true),
            (NotePromptKind::Update, false),
        ] {
            let repo = FakeCouples::new();
            repo.add_prompt(AN, NotePromptKind::Refresh);
            repo.add_prompt(AN, NotePromptKind::Update);
            let handler = AnswerNotePromptHandler::new(repo.clone());

            handler.execute(answer(kind, accept)).await.expect("answer");

            assert_eq!(repo.calls(), [Call::DeletePrompt(AN, kind)], "{kind}");
            assert!(repo.wiped().is_empty(), "{kind} {accept}");
            let other = match kind {
                NotePromptKind::Refresh => NotePromptKind::Update,
                NotePromptKind::Update => NotePromptKind::Refresh,
            };
            assert_eq!(repo.prompts(), [(AN, other)], "{kind} {accept}");
        }
    }
}
