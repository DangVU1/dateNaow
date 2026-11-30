use std::future::Future;

use uuid::Uuid;

use crate::modules::partner_notes::domain::{NoteBody, PartnerBirthday, PartnerNote};

/// Most notes one author may keep (P21).
pub const MAX_NOTES_PER_AUTHOR: i64 = 100;

#[derive(Debug, thiserror::Error)]
pub enum PartnerNoteRepoError {
    /// Any storage failure. The source is kept for logs, never sent to clients.
    #[error("partner note storage error")]
    Database(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// Storage of notes and birthdays. Every function takes the author's id and
/// only ever reads or changes that author's rows (P23): there is no lookup by
/// note id alone.
pub trait PartnerNoteRepository: Send + Sync + 'static {
    /// The author's notes, oldest first.
    fn list(
        &self,
        author_id: Uuid,
    ) -> impl Future<Output = Result<Vec<PartnerNote>, PartnerNoteRepoError>> + Send;

    fn count(
        &self,
        author_id: Uuid,
    ) -> impl Future<Output = Result<i64, PartnerNoteRepoError>> + Send;

    fn create(
        &self,
        author_id: Uuid,
        body: &NoteBody,
    ) -> impl Future<Output = Result<PartnerNote, PartnerNoteRepoError>> + Send;

    /// `None` when the author has no note with this id.
    fn update(
        &self,
        author_id: Uuid,
        id: Uuid,
        body: &NoteBody,
    ) -> impl Future<Output = Result<Option<PartnerNote>, PartnerNoteRepoError>> + Send;

    /// `false` when the author has no note with this id.
    fn delete(
        &self,
        author_id: Uuid,
        id: Uuid,
    ) -> impl Future<Output = Result<bool, PartnerNoteRepoError>> + Send;

    fn get_birthday(
        &self,
        author_id: Uuid,
    ) -> impl Future<Output = Result<Option<PartnerBirthday>, PartnerNoteRepoError>> + Send;

    /// Creates or replaces the author's one birthday.
    fn set_birthday(
        &self,
        author_id: Uuid,
        birthday: PartnerBirthday,
    ) -> impl Future<Output = Result<(), PartnerNoteRepoError>> + Send;

    /// Succeeds also when no birthday was set.
    fn clear_birthday(
        &self,
        author_id: Uuid,
    ) -> impl Future<Output = Result<(), PartnerNoteRepoError>> + Send;
}
