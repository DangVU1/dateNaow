//! Keyword kinds of the dictionary (P19).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// What a dictionary entry means to the analyser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeywordKind {
    /// A gift; has a canonical `gift_name` and tags.
    Gift,
    /// A context or interest tag (`mệt` → `thư giãn`).
    Context,
    /// "Very wanted" (`rất muốn`, `mê`).
    Intensity,
    /// A negation (`không`, `không thích`).
    Negation,
    /// A word skipped by negation and by the unrecognised-phrase list.
    Stopword,
    /// Teencode, replaced by its `replacement` before matching.
    Alias,
}

impl KeywordKind {
    pub const ALL: [Self; 6] = [
        Self::Gift,
        Self::Context,
        Self::Intensity,
        Self::Negation,
        Self::Stopword,
        Self::Alias,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gift => "gift",
            Self::Context => "context",
            Self::Intensity => "intensity",
            Self::Negation => "negation",
            Self::Stopword => "stopword",
            Self::Alias => "alias",
        }
    }

    /// Only gifts and contexts carry tags.
    pub fn takes_tags(self) -> bool {
        matches!(self, Self::Gift | Self::Context)
    }
}

impl fmt::Display for KeywordKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Returned by `KeywordKind::from_str` for a value outside the six kinds.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown keyword kind")]
pub struct ParseKeywordKindError;

impl FromStr for KeywordKind {
    type Err = ParseKeywordKindError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.as_str() == s)
            .ok_or(ParseKeywordKindError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_six_values() {
        let cases = [
            ("gift", KeywordKind::Gift),
            ("context", KeywordKind::Context),
            ("intensity", KeywordKind::Intensity),
            ("negation", KeywordKind::Negation),
            ("stopword", KeywordKind::Stopword),
            ("alias", KeywordKind::Alias),
        ];
        for (raw, expected) in cases {
            assert_eq!(raw.parse::<KeywordKind>(), Ok(expected));
            assert_eq!(expected.as_str(), raw);
            assert_eq!(expected.to_string(), raw);
            let json = serde_json::to_string(&expected).expect("serialize kind");
            assert_eq!(json, format!("\"{raw}\""));
            let back: KeywordKind = serde_json::from_str(&json).expect("deserialize kind");
            assert_eq!(back, expected);
        }
    }

    #[test]
    fn rejects_unknown_value() {
        assert_eq!("Gift".parse::<KeywordKind>(), Err(ParseKeywordKindError));
        assert_eq!("".parse::<KeywordKind>(), Err(ParseKeywordKindError));
        assert_eq!("tag".parse::<KeywordKind>(), Err(ParseKeywordKindError));
    }

    #[test]
    fn only_gift_and_context_take_tags() {
        let with_tags: Vec<_> = KeywordKind::ALL
            .into_iter()
            .filter(|k| k.takes_tags())
            .collect();
        assert_eq!(with_tags, [KeywordKind::Gift, KeywordKind::Context]);
    }
}
