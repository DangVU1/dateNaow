//! Use case (admin): one page of the keyword dictionary, filtered by kind and
//! by phrase prefix (P30).

mod handler;
mod query;

pub use handler::ListKeywordsHandler;
pub use query::ListKeywordsQuery;
