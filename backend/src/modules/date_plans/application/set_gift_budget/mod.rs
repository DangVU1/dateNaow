//! Use case: set or delete one's own gift budget for a plan (P32). Nobody
//! else ever sees it.

mod command;
mod handler;

pub use command::SetGiftBudgetCommand;
pub use handler::SetGiftBudgetHandler;
