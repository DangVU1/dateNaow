//! HTTP layer of the gifts module. Plan 4 Task 3: the admin API of the gift
//! idea catalogue and the gift types. Task 6: the gift suggestion API.

pub mod dto;
pub mod handlers;
pub mod routes;

pub use routes::{admin_routes, routes};
