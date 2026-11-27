use crate::shared::actor::Actor;

#[derive(Debug, Clone, Copy)]
pub struct ClearPartnerBirthdayCommand {
    pub actor: Actor,
}
