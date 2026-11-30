use crate::modules::couples::domain::{CoupleView, OpenInvite};
use crate::shared::actor::Actor;

#[derive(Debug, Clone, Copy)]
pub struct GetMyCoupleQuery {
    pub actor: Actor,
}

/// What the actor sees on the "Người ấy" page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MyCouple {
    /// Not linked; `invite` is the actor's open code, if any.
    Single { invite: Option<OpenInvite> },
    /// Linked: only the partner's email, the link date and the anniversary
    /// (P24).
    Linked(CoupleView),
}
