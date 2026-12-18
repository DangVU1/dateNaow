//! Use case: the user's calendar occasions of the next 365 days for "Gợi ý
//! quà" → "Dịp lễ" (P52): every holiday (O12(a)), the partner's birthday
//! from the user's own notes and the current couple's anniversary, each
//! with the user's own gift budget.

mod handler;
mod query;

pub use handler::ListOccasionsHandler;
pub use query::{CalendarKind, ListOccasionsQuery, OccasionItem};
