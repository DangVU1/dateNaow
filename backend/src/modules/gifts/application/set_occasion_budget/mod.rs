//! Use case: set or delete the user's own gift budget of an occasion (P52,
//! P53). A plan occasion (also a calendar occasion on a plan's day, P49)
//! keeps it in `date_plan_gift_budgets` through `date_plans`'
//! `SetGiftBudgetHandler`, which tells nobody (no WebSocket event, P42,
//! P63); any other occasion in the user's own `gift_occasions` row.

mod command;
mod handler;

pub use command::SetOccasionBudgetCommand;
pub use handler::SetOccasionBudgetHandler;
