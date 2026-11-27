//! `wishes` module: "Kho mong muốn", the private one-line wish list (spec
//! §6.4). Only the owner ever sees a wish (P23); the partner only ever gets a
//! gift suggestion computed from it (plan 4).

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod presentation;
