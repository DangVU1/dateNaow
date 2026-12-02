//! HTTP layer of the places module: place search for signed-in users and
//! the admin API of the catalogue.

pub mod dto;
pub mod handlers;
pub mod routes;

pub use routes::{admin_routes, routes};
