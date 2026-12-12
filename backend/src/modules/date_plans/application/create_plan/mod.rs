//! Use case: create a date plan, together or surprise (P31, P32).

mod command;
mod handler;

pub use command::CreatePlanCommand;
pub use handler::CreatePlanHandler;
