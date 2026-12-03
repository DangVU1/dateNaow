//! Use case: store one's own location for a plan, from the browser or as a
//! chosen area (P33). Only used for place suggestions; nobody else ever
//! sees it.

mod command;
mod handler;

pub use command::SetLocationCommand;
pub use handler::SetLocationHandler;
