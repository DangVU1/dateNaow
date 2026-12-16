//! Gifts application layer. Plan 4 Task 3 adds the admin use cases of the
//! gift idea catalogue (P56) and the list of dictionary gift types; each
//! calls `actor.require_admin()` before anything else (P29).

#[cfg(test)]
mod admin_use_cases_tests;
pub mod create_gift_idea;
pub mod error;
mod filters;
pub mod get_gift_idea_admin;
pub mod list_gift_ideas_admin;
pub mod list_gift_types;
pub mod set_gift_idea_hidden;
#[cfg(test)]
pub(crate) mod test_support;
pub mod update_gift_idea;

pub use error::GiftsError;
pub use filters::MAX_SEARCH_CHARS;
