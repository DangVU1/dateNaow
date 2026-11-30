//! Use case: the liked and disliked tags of all of an author's notes. Used
//! internally by place and gift recommendation (plans 3 and 4); there is no
//! HTTP route for it, so the analysis never reaches a client (P23).

mod handler;
mod query;

pub use handler::GetPartnerTagsHandler;
pub use query::{GetPartnerTagsQuery, PartnerTags};
