//! Gifts domain: holidays and occasion keys (P49), the occasion calendar
//! (spec §7.3, O11, O12), and when the cat reminds or suggests (P50, P51).
//! No dependency on Axum, SQLx, tokio, HTTP or a clock (CLAUDE.md §3.1):
//! every service takes `today`/`now` as a parameter.

/// An enum stored or sent as a fixed snake_case code: `as_str`, `ALL`,
/// `Display` and `FromStr` (unknown code: `$err`).
///
/// Mirrors the `code_enum!` macro of `date_plans::domain`, which is local to
/// that module. Moving one shared copy to `shared` is a later cleanup.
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

pub mod enums {
    pub mod holiday;
    pub mod occasion_kind;
}
pub mod services {
    pub mod calendar;
    pub mod cat_timing;
    pub mod qixi;
}
pub mod value_objects {
    pub mod occasion_key;
}

pub use enums::holiday::{Holiday, ParseHolidayError};
pub use enums::occasion_kind::OccasionKind;
pub use services::calendar::{CalendarInput, CalendarOccasion};
pub use services::cat_timing::{AppearanceState, Reminder, ReminderStage, ReminderState, Window};
pub use value_objects::occasion_key::{InvalidKey, OccasionKey};
