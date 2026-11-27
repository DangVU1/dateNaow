//! Text-analysis application layer: the in-memory dictionary, the
//! `TextAnalysis` service used by other modules, and the use cases.

pub mod error;
pub mod record_unrecognized;
pub mod services;
#[cfg(test)]
pub(crate) mod test_support;

pub use crate::modules::text_analysis::domain::MIN_DISTINCT_USERS;
pub use error::TextAnalysisError;
pub use services::{DictionaryStore, TextAnalysis};
