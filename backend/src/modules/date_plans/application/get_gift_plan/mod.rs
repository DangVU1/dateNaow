//! Internal use case (no HTTP route): one plan a user may see, with the
//! user's own gift budget and the plan's phase, for gift suggestions on a
//! `plan-{id}` occasion (plan 4).

mod handler;

pub use handler::GetGiftPlanHandler;
