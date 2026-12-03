//! Use case: change the start time, the outing budget or (surprise only) the
//! partner area of an upcoming plan (P31, DECISIONS #41).

mod command;
mod handler;

pub use command::UpdatePlanCommand;
pub use handler::UpdatePlanHandler;
