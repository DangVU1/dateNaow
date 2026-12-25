//! Code shared by every module: clock, errors, extractors, health check,
//! pagination, user-text cleaning, `LIKE` patterns, Vietnam dates and the
//! OpenAPI document.

pub mod actor;
pub mod client_ip;
pub mod clock;
pub mod error;
pub mod extract;
pub mod health;
pub mod openapi;
pub mod pagination;
pub mod sql;
pub mod text;
pub mod time;
