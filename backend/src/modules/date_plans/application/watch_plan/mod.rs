//! Use case: may this person watch a plan's live signals (P42)? Only an
//! upcoming plan they may see; everything else is refused before the
//! WebSocket says anything.

mod handler;
mod query;

pub use handler::WatchPlanHandler;
pub use query::WatchPlanQuery;
