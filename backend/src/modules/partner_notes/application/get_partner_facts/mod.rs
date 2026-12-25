//! Use case: what gift reminders need from an author's own "Về người ấy"
//! (plan 4): the partner's birthday (day and month) and whether the author
//! has written any note. Internal only; there is no HTTP route for it.

mod handler;
mod query;

pub use handler::GetPartnerFactsHandler;
pub use query::PartnerFacts;
