use std::fmt;

use crate::shared::actor::Actor;

/// Raw query-string values, validated by the handler after the admin check
/// (DECISIONS #28).
#[derive(Clone)]
pub struct ListGiftIdeasAdminQuery {
    pub actor: Actor,
    pub q: Option<String>,
    /// `true` or `false`; missing means both.
    pub hidden: Option<String>,
    pub page: Option<String>,
    pub per_page: Option<String>,
}

/// Written by hand: the search text never reaches a log (P63).
impl fmt::Debug for ListGiftIdeasAdminQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ListGiftIdeasAdminQuery")
            .field("actor", &self.actor)
            .field("hidden", &self.hidden)
            .field("page", &self.page)
            .field("per_page", &self.per_page)
            .finish_non_exhaustive()
    }
}
