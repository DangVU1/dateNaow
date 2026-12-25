//! Gifts application layer. Plan 4 Task 3 adds the admin use cases of the
//! gift idea catalogue (P56) and the list of dictionary gift types; each
//! calls `actor.require_admin()` before anything else (P29). Task 6 adds
//! the gift suggestion use cases of the signed-in user: the occasion list,
//! budgets, suggestions and answers, all built on `occasion_context`.
//! Task 7 adds the cat's next bubble: reminders and random suggestions.

#[cfg(test)]
mod admin_use_cases_tests;
pub mod answer_gift;
pub mod create_gift_idea;
pub mod error;
mod filters;
pub mod get_gift_idea_admin;
pub mod list_gift_ideas_admin;
pub mod list_gift_types;
pub mod list_occasions;
pub mod next_cat_bubble;
pub mod occasion_context;
pub mod set_gift_idea_hidden;
pub mod set_occasion_budget;
pub mod suggest_gift;
#[cfg(test)]
mod suggestion_use_cases_tests;
#[cfg(test)]
pub(crate) mod test_support;
pub mod update_gift_idea;

pub use error::GiftsError;
pub use filters::MAX_SEARCH_CHARS;
