use crate::modules::partner_notes::application::PartnerNotesError;
use crate::modules::partner_notes::application::delete_partner_note::DeletePartnerNoteCommand;
use crate::modules::partner_notes::domain::PartnerNoteRepository;

pub struct DeletePartnerNoteHandler<R> {
    notes: R,
}

impl<R: PartnerNoteRepository> DeletePartnerNoteHandler<R> {
    pub fn new(notes: R) -> Self {
        Self { notes }
    }

    /// `NotFound` when the actor has no note with this id, admins included
    /// (P23).
    pub async fn execute(
        &self,
        command: DeletePartnerNoteCommand,
    ) -> Result<(), PartnerNotesError> {
        if self.notes.delete(command.actor.user_id, command.id).await? {
            Ok(())
        } else {
            Err(PartnerNotesError::NotFound)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::partner_notes::application::test_support::{
        ADMIN, FakeNotes, OWNER, STRANGER, admin, user,
    };

    #[tokio::test]
    async fn owner_deletes_own_note() {
        let repo = FakeNotes::new();
        let note = repo.seed(OWNER, "Thích son");
        DeletePartnerNoteHandler::new(repo.clone())
            .execute(DeletePartnerNoteCommand {
                actor: user(OWNER),
                id: note.id,
            })
            .await
            .expect("delete");
        assert!(repo.notes().is_empty());
    }

    #[tokio::test]
    async fn stranger_delete_is_not_found() {
        let repo = FakeNotes::new();
        let note = repo.seed(OWNER, "Thích son");
        let error = DeletePartnerNoteHandler::new(repo.clone())
            .execute(DeletePartnerNoteCommand {
                actor: user(STRANGER),
                id: note.id,
            })
            .await
            .expect_err("not the author");
        assert!(matches!(error, PartnerNotesError::NotFound), "{error:?}");
        assert_eq!(repo.notes(), [note]);
        assert_eq!(repo.calls(), [("delete", STRANGER)]);
    }

    #[tokio::test]
    async fn admin_delete_is_not_found() {
        let repo = FakeNotes::new();
        let note = repo.seed(OWNER, "Thích son");
        let error = DeletePartnerNoteHandler::new(repo.clone())
            .execute(DeletePartnerNoteCommand {
                actor: admin(),
                id: note.id,
            })
            .await
            .expect_err("admins have no access to notes");
        assert!(matches!(error, PartnerNotesError::NotFound), "{error:?}");
        assert_eq!(repo.notes(), [note]);
        assert_eq!(repo.calls(), [("delete", ADMIN)]);
    }
}
