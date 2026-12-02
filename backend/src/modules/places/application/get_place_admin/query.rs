use uuid::Uuid;

use crate::shared::actor::Actor;

#[derive(Debug, Clone)]
pub struct GetPlaceAdminQuery {
    pub actor: Actor,
    pub id: Uuid,
}
