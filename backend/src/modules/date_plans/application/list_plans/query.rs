use crate::shared::actor::Actor;

/// Raw query-string values, validated by the handler (DECISIONS #28).
#[derive(Debug, Clone)]
pub struct ListPlansQuery {
    pub actor: Actor,
    /// `upcoming` (default) or `past`.
    pub scope: Option<String>,
    pub page: Option<String>,
    pub per_page: Option<String>,
}
