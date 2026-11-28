//! HTTP layer of the text_analysis module: the admin API for the keyword
//! dictionary and the unrecognised-phrase list. Mounted under
//! `/api/v1/admin` by `admin::presentation::routes`.

pub mod dto;
pub mod handlers;
pub mod routes;

pub use routes::admin_routes;
