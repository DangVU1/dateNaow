//! `date_plans` module: date plans, their private gift budgets and
//! locations, the place-picking chat and the pending pick (spec §6.5, §6.6,
//! P31-P36, P40, P41).
//!
//! Module boundaries: the domain uses the public domain types of `places`
//! (`GeoPoint`); the repository reads `couples`/`couple_members` (lock order
//! and visibility) and `places` (hidden or not) in SQL only; the application
//! layer reads place cards through `places::application::PlaceCatalog`
//! (P44).

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod presentation;
