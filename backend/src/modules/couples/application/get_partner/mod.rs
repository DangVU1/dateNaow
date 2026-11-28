//! Internal use case (no HTTP route): who the user is linked with, for date
//! plans and gift suggestions (plans 3 and 4).

mod handler;

pub use handler::{GetPartnerHandler, PartnerLink};
