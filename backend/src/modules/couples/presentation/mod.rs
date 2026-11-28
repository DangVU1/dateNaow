//! HTTP layer of the couples module: `/api/v1/couple` and
//! `/api/v1/note-prompts`.

pub mod dto;
pub mod handlers;
pub mod routes;

pub use routes::routes;
