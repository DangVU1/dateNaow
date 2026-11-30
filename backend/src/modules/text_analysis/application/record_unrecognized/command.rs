use std::fmt;

use uuid::Uuid;

/// A text a user has just saved (a wish or a partner note).
pub struct RecordUnrecognizedCommand {
    pub user_id: Uuid,
    pub text: String,
}

/// Written by hand so the user's text is never printed.
impl fmt::Debug for RecordUnrecognizedCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecordUnrecognizedCommand")
            .field("user_id", &self.user_id)
            .finish_non_exhaustive()
    }
}
