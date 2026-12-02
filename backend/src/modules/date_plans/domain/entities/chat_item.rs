//! Lines of the place-picking chat (P35): place cards, quick replies and
//! system lines.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::modules::date_plans::domain::enums::quick_reply::QuickReply;
use crate::modules::date_plans::domain::enums::system_event::SystemEvent;
use crate::modules::date_plans::domain::value_objects::custom_place::CustomPlace;

/// Most lines one plan may hold, system lines included (P35). Users get
/// 409 `limit_reached` when adding beyond it; system lines are always
/// written so an edit or an answer is never blocked.
pub const MAX_ITEMS_PER_PLAN: i64 = 300;

code_enum! {
    /// Stored kind of a line.
    pub enum ItemKind / ParseItemKindError ("chat item kind") {
        /// A catalogue place or a custom place.
        Place => "place",
        QuickReply => "quick_reply",
        System => "system",
    }
}

/// What a line says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemContent {
    /// A card of a catalogue place (by id).
    Place(Uuid),
    /// A card of a place typed in by hand.
    Custom(CustomPlace),
    QuickReply(QuickReply),
    System(SystemEvent),
}

impl ItemContent {
    pub fn kind(&self) -> ItemKind {
        match self {
            Self::Place(_) | Self::Custom(_) => ItemKind::Place,
            Self::QuickReply(_) => ItemKind::QuickReply,
            Self::System(_) => ItemKind::System,
        }
    }

    /// A place card, the only kind of line that can be picked or confirmed.
    pub fn is_place(&self) -> bool {
        self.kind() == ItemKind::Place
    }
}

/// A stored line. `author_id` is who wrote it or, for a system line, who
/// acted (P35); `None` once that account is gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatItem {
    pub id: Uuid,
    pub plan_id: Uuid,
    /// 1, 2, 3... within one plan.
    pub seq: i32,
    pub author_id: Option<Uuid>,
    pub content: ItemContent,
    pub created_at: DateTime<Utc>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_kinds() {
        let custom = CustomPlace::parse("Nhà", "1 A").expect("valid");
        assert_eq!(ItemContent::Place(Uuid::nil()).kind(), ItemKind::Place);
        assert_eq!(ItemContent::Custom(custom).kind(), ItemKind::Place);
        assert_eq!(
            ItemContent::QuickReply(QuickReply::TooFar).kind(),
            ItemKind::QuickReply
        );
        assert_eq!(
            ItemContent::System(SystemEvent::Confirmed).kind(),
            ItemKind::System
        );
        assert!(ItemContent::Place(Uuid::nil()).is_place());
        assert!(!ItemContent::System(SystemEvent::Confirmed).is_place());
        for kind in ItemKind::ALL {
            assert_eq!(kind.as_str().parse::<ItemKind>(), Ok(*kind));
        }
    }

    #[test]
    fn debug_hides_custom_place_text() {
        let content = ItemContent::Custom(CustomPlace::parse("Bí mật", "1 A").expect("valid"));
        assert!(!format!("{content:?}").contains("Bí mật"));
    }
}
