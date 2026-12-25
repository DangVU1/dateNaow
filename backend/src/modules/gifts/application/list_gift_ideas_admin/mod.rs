//! Use case (admin): one page of the gift idea catalogue, hidden ideas
//! included, filtered by search text and by hidden state.

mod handler;
mod query;

pub use handler::ListGiftIdeasAdminHandler;
pub use query::ListGiftIdeasAdminQuery;
