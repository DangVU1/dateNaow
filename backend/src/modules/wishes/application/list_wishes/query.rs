use crate::shared::actor::Actor;

#[derive(Debug, Clone, Copy)]
pub struct ListWishesQuery {
    pub actor: Actor,
}
