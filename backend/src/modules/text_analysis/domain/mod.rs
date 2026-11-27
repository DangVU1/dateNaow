//! Text-analysis domain: sentence normalisation, price reading, the keyword
//! dictionary and the free-text analyser (spec §7.2, P18, P19).
//! No dependency on Axum, SQLx, tokio or HTTP (CLAUDE.md §3.1); the
//! repository traits are implemented in `infrastructure`.

pub mod entities {
    pub mod dictionary;
}
pub mod enums {
    pub mod keyword_kind;
}
pub mod repositories {
    pub mod keyword_repository;
    pub mod unrecognized_repository;
}
pub mod services {
    pub mod analyzer;
    pub mod normalize;
    pub mod price;
}
pub mod value_objects {
    pub mod keyword;
    pub mod phrase;
}

pub use entities::dictionary::Dictionary;
pub use enums::keyword_kind::{KeywordKind, ParseKeywordKindError};
pub use repositories::keyword_repository::{KeywordFilter, KeywordRepoError, KeywordRepository};
pub use repositories::unrecognized_repository::{
    MIN_DISTINCT_USERS, UNRECOGNIZED_RETENTION_DAYS, UnrecognizedEntry, UnrecognizedRecord,
    UnrecognizedRepoError, UnrecognizedRepository,
};
pub use services::analyzer::{
    NoteAnalysis, WishAnalysis, WishItem, analyze_note, analyze_wish, unrecognized_phrases,
};
pub use value_objects::keyword::{FieldErrors, Keyword, MAX_GIFT_NAME_CHARS, MAX_TAGS, NewKeyword};
pub use value_objects::phrase::{MAX_PHRASE_CHARS, MAX_PHRASE_WORDS, Phrase, PhraseError};
