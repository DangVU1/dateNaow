//! Date plans domain: the plan and who may see it (P31), budgets (P32),
//! locations and the fixed list of areas (P33, plan 3 Appendix A), chat
//! lines, picks (P35, P36) and the repository contract. No dependency on
//! Axum, SQLx, tokio or HTTP (CLAUDE.md §3.1).

use std::collections::BTreeMap;

/// An enum stored or sent as a fixed snake_case code: `as_str`, `ALL`,
/// `Display` and `FromStr` (unknown code: `$err`). Codes are checked here,
/// not by a database `CHECK`, where the plan says so (Task 4: quick replies
/// and system lines can grow without a migration).
macro_rules! code_enum {
    (
        $(#[$meta:meta])*
        pub enum $name:ident / $err:ident ($what:literal) {
            $($(#[$vmeta:meta])* $variant:ident => $code:literal,)+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $($(#[$vmeta])* $variant,)+
        }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            pub fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $code,)+
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        #[doc = concat!("Returned by `", stringify!($name), "::from_str` for an unknown code.")]
        #[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
        #[error("unknown {}", $what)]
        pub struct $err;

        impl std::str::FromStr for $name {
            type Err = $err;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                Self::ALL
                    .iter()
                    .copied()
                    .find(|value| value.as_str() == s)
                    .ok_or($err)
            }
        }
    };
}

pub mod entities {
    pub mod chat_item;
    pub mod date_plan;
    pub mod gift_plan;
    pub mod pick;
}
pub mod enums {
    pub mod mode;
    pub mod quick_reply;
    pub mod system_event;
}
pub mod repositories {
    pub mod date_plan_repository;
}
pub mod value_objects {
    pub mod areas;
    pub mod budget;
    pub mod custom_place;
    pub mod location;
}

/// Field name to error codes. Same shape as `shared::error::FieldErrors`,
/// defined here so the domain does not depend on the HTTP layer.
pub type FieldErrors = BTreeMap<String, Vec<String>>;

pub use entities::chat_item::{
    ChatItem, ItemContent, ItemKind, MAX_ITEMS_PER_PLAN, ParseItemKindError,
};
pub use entities::date_plan::{
    CancelReason, DatePlan, MAX_MONTHS_AHEAD, ParseCancelReasonError, ParsePlanStatusError, Phase,
    PlanStatus, Viewer, phase_at, start_is_allowed, viewer_of, visibility,
};
pub use entities::gift_plan::GiftPlan;
pub use entities::pick::{ParsePickStatusError, Pick, PickStatus};
pub use enums::mode::{Mode, ParseModeError};
pub use enums::quick_reply::{ParseQuickReplyError, QuickReply};
pub use enums::system_event::{ParseSystemEventError, SystemEvent};
pub use repositories::date_plan_repository::{
    CancelOutcome, ConfirmedPlace, DatePlanRepoError, DatePlanRepository, ListScope, LocationFlags,
    NewDatePlan, PlanChanges, PlanListEntry, StorageError, UpdateOutcome,
};
pub use value_objects::areas::{Area, Areas};
pub use value_objects::budget::{
    Budget, BudgetOutOfRange, MAX_GIFT_VND, MAX_OUTING_VND, MIN_GIFT_VND, MIN_OUTING_VND,
};
pub use value_objects::custom_place::{
    CustomPlace, MAX_CUSTOM_ADDRESS_CHARS, MAX_CUSTOM_NAME_CHARS,
};
pub use value_objects::location::{
    LocationSource, ParseLocationSourceError, PlanLocation, UserLocation,
};
