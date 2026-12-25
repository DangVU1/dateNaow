//! Use case (admin): the gift types an idea may have, i.e. the distinct
//! gift names of the keyword dictionary, read through `text_analysis`.

mod handler;
mod query;

pub use handler::ListGiftTypesHandler;
pub use query::ListGiftTypesQuery;
