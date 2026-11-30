use std::fmt;

use chrono::{DateTime, Utc};
use uuid::Uuid;

/// One stored "Về người ấy" note. `body` was a valid `NoteBody` when saved.
#[derive(Clone, PartialEq, Eq)]
pub struct PartnerNote {
    pub id: Uuid,
    pub author_id: Uuid,
    pub body: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Written by hand so the note text is never printed.
impl fmt::Debug for PartnerNote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PartnerNote")
            .field("id", &self.id)
            .field("author_id", &self.author_id)
            .field("created_at", &self.created_at)
            .field("updated_at", &self.updated_at)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_hides_the_body() {
        let note = PartnerNote {
            id: Uuid::from_u128(1),
            author_id: Uuid::from_u128(2),
            body: "bí mật CANARY".to_owned(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let debug = format!("{note:?}");
        assert!(!debug.contains("CANARY"), "{debug}");
    }
}
