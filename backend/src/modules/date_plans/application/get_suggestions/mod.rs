//! Use case: the places suggested for a date plan (spec §7.1, P34), ranked
//! around the midpoint of the people's locations. Only the ranked places
//! leave this use case: never a score, a distance, a location or the
//! midpoint (P33).

mod handler;
mod query;

pub use handler::{GetSuggestionsHandler, Suggestions};
pub use query::GetSuggestionsQuery;
