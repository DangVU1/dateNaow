//! Use case: the wishes of the giver's linked partner that name at least one
//! known gift, analysed against the current dictionary. The only way wishes
//! are read for someone other than their owner (plan 4): used internally by
//! gift selection; there is no HTTP route for it, so neither the analysis
//! nor the wish text ever reaches a client from here (P23).

mod handler;
mod query;

pub use handler::GetWishesForGiverHandler;
pub use query::{AnalyzedWish, GetWishesForGiverQuery};
