//! HTTP layer of the partner_notes module: `/api/v1/partner-notes`.

pub mod dto;
pub mod handlers;
pub mod routes;

pub use routes::routes;
