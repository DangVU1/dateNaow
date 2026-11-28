//! Use case: the actor's couple status, or the actor's open invite while
//! single (P14, P24).

mod handler;
mod query;

pub use handler::GetMyCoupleHandler;
pub use query::{GetMyCoupleQuery, MyCouple};
