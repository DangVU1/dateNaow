use crate::modules::couples::application::CouplesError;
use crate::modules::couples::application::list_note_prompts::ListNotePromptsQuery;
use crate::modules::couples::domain::{CoupleRepository, NotePromptKind};

pub struct ListNotePromptsHandler<R> {
    couples: R,
}

impl<R: CoupleRepository> ListNotePromptsHandler<R> {
    pub fn new(couples: R) -> Self {
        Self { couples }
    }

    /// The actor's own pending prompts, `Refresh` first; empty when none.
    pub async fn execute(
        &self,
        query: ListNotePromptsQuery,
    ) -> Result<Vec<NotePromptKind>, CouplesError> {
        Ok(self.couples.list_prompts(query.actor.user_id).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::couples::application::test_support::{AN, BO, Call, FakeCouples, user};

    #[tokio::test]
    async fn lists_only_the_actors_prompts_refresh_first() {
        let repo = FakeCouples::new();
        repo.add_prompt(AN, NotePromptKind::Update);
        repo.add_prompt(BO, NotePromptKind::Refresh);
        repo.add_prompt(AN, NotePromptKind::Refresh);
        let handler = ListNotePromptsHandler::new(repo.clone());

        let prompts = handler
            .execute(ListNotePromptsQuery { actor: user(AN) })
            .await
            .expect("list");

        assert_eq!(prompts, [NotePromptKind::Refresh, NotePromptKind::Update]);
        assert_eq!(repo.calls(), [Call::ListPrompts(AN)]);
    }
}
