use uuid::Uuid;

use crate::shared::actor::Actor;

#[derive(Debug, Clone)]
pub struct GetGiftIdeaAdminQuery {
    pub actor: Actor,
    pub id: Uuid,
}
