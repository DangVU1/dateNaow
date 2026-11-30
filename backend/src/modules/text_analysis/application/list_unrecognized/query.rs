use crate::shared::actor::Actor;

/// Raw query-string values. There is deliberately no threshold parameter:
/// the 3-user minimum is fixed in the repository (O3).
#[derive(Debug, Clone)]
pub struct ListUnrecognizedQuery {
    pub actor: Actor,
    pub page: Option<String>,
    pub per_page: Option<String>,
}
