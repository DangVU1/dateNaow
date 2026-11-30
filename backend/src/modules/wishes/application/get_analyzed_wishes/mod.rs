//! Use case: every wish of one owner that names at least one known gift,
//! analysed against the current dictionary. Used internally by gift
//! selection (plan 4); there is no HTTP route for it, so neither the analysis
//! nor the wish text ever reaches a client from here (P23).

mod handler;
mod query;

pub use handler::GetAnalyzedWishesHandler;
pub use query::{AnalyzedWish, GetAnalyzedWishesQuery};
