//! Partner-notes domain: the note body, the partner's birthday and the
//! repository contract. No dependency on Axum, SQLx or HTTP.

use std::collections::BTreeMap;

pub mod entities {
    pub mod birthday;
    pub mod partner_note;
}
pub mod repositories {
    pub mod partner_note_repository;
}
pub mod value_objects {
    pub mod note_body;
}

/// Field name to error codes. Same shape as `shared::error::FieldErrors`,
/// defined here so the domain does not depend on the HTTP layer.
pub type FieldErrors = BTreeMap<String, Vec<String>>;

pub use entities::birthday::{MIN_BIRTH_YEAR, PartnerBirthday};
pub use entities::partner_note::PartnerNote;
pub use repositories::partner_note_repository::{
    MAX_NOTES_PER_AUTHOR, PartnerNoteRepoError, PartnerNoteRepository,
};
pub use value_objects::note_body::{MAX_NOTE_CHARS, NoteBody};

/// `{field: [code]}`.
pub(crate) fn field_error(field: &str, code: &str) -> FieldErrors {
    let mut fields = FieldErrors::new();
    fields.insert(field.to_owned(), vec![code.to_owned()]);
    fields
}
