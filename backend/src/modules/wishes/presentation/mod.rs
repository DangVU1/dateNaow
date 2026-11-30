//! HTTP layer of the wishes module: `/api/v1/wishes`.

pub mod dto;
pub mod handlers;
pub mod routes;

pub use routes::routes;
