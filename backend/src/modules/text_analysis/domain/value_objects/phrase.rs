//! A dictionary phrase (P19): normalised, 1-4 syllables, at most 60
//! characters, no digits.
//!
//! Used for keyword phrases, tags and alias replacements. Normalising with
//! the same [`normalize`] as the analyser guarantees that what an admin types
//! is stored in exactly the form sentences are matched in.

use std::fmt;

use crate::modules::text_analysis::domain::services::normalize::normalize;

/// Longest phrase, in characters (matches the `keywords.phrase` CHECK).
pub const MAX_PHRASE_CHARS: usize = 60;
/// Most syllables in a phrase: the analyser tries matches of 4 down to 1.
pub const MAX_PHRASE_WORDS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Phrase(String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PhraseError {
    #[error("phrase is empty")]
    Empty,
    #[error("phrase is longer than {MAX_PHRASE_CHARS} characters")]
    TooLong,
    #[error("phrase has more than {MAX_PHRASE_WORDS} syllables")]
    TooManyWords,
    #[error("phrase contains digits")]
    HasDigits,
}

impl PhraseError {
    /// The field error code sent to clients.
    pub fn code(self) -> &'static str {
        match self {
            Self::Empty => "required",
            Self::TooLong => "too_long",
            Self::TooManyWords => "too_many_words",
            Self::HasDigits => "has_digits",
        }
    }
}

impl Phrase {
    /// Normalises `raw` (NFC, lower case, punctuation removed, spaces
    /// collapsed) and checks the limits.
    pub fn parse(raw: &str) -> Result<Self, PhraseError> {
        let normalized = normalize(raw);
        if normalized.is_empty() {
            return Err(PhraseError::Empty);
        }
        if normalized.chars().any(char::is_numeric) {
            return Err(PhraseError::HasDigits);
        }
        if normalized.chars().count() > MAX_PHRASE_CHARS {
            return Err(PhraseError::TooLong);
        }
        if normalized.split(' ').count() > MAX_PHRASE_WORDS {
            return Err(PhraseError::TooManyWords);
        }
        Ok(Self(normalized))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The syllables of the phrase.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.0.split(' ')
    }

    pub fn word_count(&self) -> usize {
        self.words().count()
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl fmt::Display for Phrase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_normalises() {
        let phrase = Phrase::parse("  Nến   THƠM! ").expect("valid phrase");
        assert_eq!(phrase.as_str(), "nến thơm");
        assert_eq!(phrase.word_count(), 2);
        assert_eq!(phrase.words().collect::<Vec<_>>(), ["nến", "thơm"]);
        let nfd = Phrase::parse("ne\u{0302}\u{0301}n tho\u{031b}m").expect("valid phrase");
        assert_eq!(nfd, phrase);
    }

    #[test]
    fn phrase_rejects_digits_and_five_words() {
        assert_eq!(Phrase::parse("iphone 15"), Err(PhraseError::HasDigits));
        assert_eq!(Phrase::parse("300k"), Err(PhraseError::HasDigits));
        assert_eq!(
            Phrase::parse("một hai ba bốn năm"),
            Err(PhraseError::TooManyWords)
        );
        assert!(Phrase::parse("một hai ba bốn").is_ok());
    }

    #[test]
    fn rejects_empty_and_punctuation_only() {
        assert_eq!(Phrase::parse(""), Err(PhraseError::Empty));
        assert_eq!(Phrase::parse("   "), Err(PhraseError::Empty));
        assert_eq!(Phrase::parse("!!! ..."), Err(PhraseError::Empty));
    }

    #[test]
    fn rejects_longer_than_sixty_characters() {
        let at_limit = "a".repeat(MAX_PHRASE_CHARS);
        assert!(Phrase::parse(&at_limit).is_ok());
        let too_long = "a".repeat(MAX_PHRASE_CHARS + 1);
        assert_eq!(Phrase::parse(&too_long), Err(PhraseError::TooLong));
        // Length counts characters, not bytes.
        let accented = "ữ".repeat(MAX_PHRASE_CHARS);
        assert!(Phrase::parse(&accented).is_ok());
    }

    #[test]
    fn error_codes_match_api_contract() {
        assert_eq!(PhraseError::Empty.code(), "required");
        assert_eq!(PhraseError::TooLong.code(), "too_long");
        assert_eq!(PhraseError::TooManyWords.code(), "too_many_words");
        assert_eq!(PhraseError::HasDigits.code(), "has_digits");
    }
}
