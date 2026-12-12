use std::fmt;

use uuid::Uuid;

use crate::shared::actor::Actor;

/// Raw values from the request: exactly one of `place_id`,
/// `custom_name` + `custom_address` and `quick_code`, checked by the
/// handler.
#[derive(Clone)]
pub struct AddItemCommand {
    pub actor: Actor,
    pub plan_id: Uuid,
    pub place_id: Option<Uuid>,
    pub custom_name: Option<String>,
    pub custom_address: Option<String>,
    pub quick_code: Option<String>,
}

/// Written by hand: custom place text never reaches a log (P43).
impl fmt::Debug for AddItemCommand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AddItemCommand")
            .field("actor", &self.actor)
            .field("plan_id", &self.plan_id)
            .field("place_id", &self.place_id)
            .field("custom", &self.custom_name.is_some())
            .field("quick_code", &self.quick_code.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::actor::Role;

    #[test]
    fn debug_hides_custom_text() {
        let command = AddItemCommand {
            actor: Actor {
                user_id: Uuid::nil(),
                role: Role::User,
            },
            plan_id: Uuid::nil(),
            place_id: None,
            custom_name: Some("Nhà Bí Mật".to_owned()),
            custom_address: Some("7 Hẻm Kín".to_owned()),
            quick_code: None,
        };
        let debug = format!("{command:?}");
        assert!(
            !debug.contains("Bí Mật") && !debug.contains("Hẻm"),
            "{debug}"
        );
    }
}
