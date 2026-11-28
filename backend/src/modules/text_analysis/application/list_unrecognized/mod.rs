//! Use case (admin): one page of the unrecognised phrases written by at
//! least `MIN_DISTINCT_USERS` users (P15, DECISIONS #20).

mod handler;
mod query;

pub use handler::ListUnrecognizedHandler;
pub use query::ListUnrecognizedQuery;
