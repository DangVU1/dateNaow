//! Use case (admin): one page of the catalogue, hidden places included,
//! filtered by search text and by hidden state.

mod handler;
mod query;

pub use handler::ListPlacesAdminHandler;
pub use query::ListPlacesAdminQuery;
