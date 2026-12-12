//! Use case: list the plans the asking person may see, upcoming or past
//! (P31), each with the name of its confirmed place.

mod handler;
mod query;

pub use handler::{ListPlansHandler, PlanSummary};
pub use query::ListPlansQuery;
