use std::fmt;

use chrono::{DateTime, Utc};
use uuid::Uuid;

/// One stored wish. `body` was a valid `WishBody` when saved.
#[derive(Clone, PartialEq, Eq)]
pub struct Wish {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub body: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Written by hand so the wish text is never printed.
impl fmt::Debug for Wish {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Wish")
            .field("id", &self.id)
            .field("owner_id", &self.owner_id)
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
        let wish = Wish {
            id: Uuid::from_u128(1),
            owner_id: Uuid::from_u128(2),
            body: "bí mật CANARY".to_owned(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        let debug = format!("{wish:?}");
        assert!(!debug.contains("CANARY"), "{debug}");
    }
}
