use crate::shared::actor::Actor;

/// Raw query-string values, validated by the handler after the admin check.
#[derive(Debug, Clone)]
pub struct ListKeywordsQuery {
    pub actor: Actor,
    /// One of the six kinds; missing means every kind.
    pub kind: Option<String>,
    /// Phrase prefix, normalised like a phrase; blank means no filter.
    pub q: Option<String>,
    pub page: Option<String>,
    pub per_page: Option<String>,
}
