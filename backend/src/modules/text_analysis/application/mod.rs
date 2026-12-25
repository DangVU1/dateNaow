//! Text-analysis application layer: the in-memory dictionary, the
//! `TextAnalysis` service used by other modules, and the use cases. The
//! admin use cases call `actor.require_admin()` before anything else (P29).

#[cfg(test)]
mod admin_use_cases_tests;
pub mod create_keyword;
pub mod delete_keyword;
pub mod dismiss_unrecognized;
pub mod error;
pub mod list_gift_names;
pub mod list_keywords;
pub mod list_unrecognized;
pub mod record_unrecognized;
pub mod services;
#[cfg(test)]
pub(crate) mod test_support;
pub mod update_keyword;

pub use crate::modules::text_analysis::domain::MIN_DISTINCT_USERS;
pub use error::TextAnalysisError;
pub use services::{DictionaryStore, TextAnalysis};
