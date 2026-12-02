//! Place categories (P39).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// What kind of place it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    /// Quán ăn.
    Food,
    /// Cà phê.
    Cafe,
    /// Quán bar.
    Bar,
    /// Hoạt động (bowling, xem phim, ...).
    Activity,
    /// Anything else.
    Other,
}

impl Category {
    pub const ALL: [Self; 5] = [
        Self::Food,
        Self::Cafe,
        Self::Bar,
        Self::Activity,
        Self::Other,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Food => "food",
            Self::Cafe => "cafe",
            Self::Bar => "bar",
            Self::Activity => "activity",
            Self::Other => "other",
        }
    }
}

impl fmt::Display for Category {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Returned by `Category::from_str` for a value outside the five categories.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown place category")]
pub struct ParseCategoryError;

impl FromStr for Category {
    type Err = ParseCategoryError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|c| c.as_str() == s)
            .ok_or(ParseCategoryError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_all_five_values() {
        let cases = [
            ("food", Category::Food),
            ("cafe", Category::Cafe),
            ("bar", Category::Bar),
            ("activity", Category::Activity),
            ("other", Category::Other),
        ];
        for (raw, expected) in cases {
            assert_eq!(raw.parse::<Category>(), Ok(expected));
            assert_eq!(expected.as_str(), raw);
            assert_eq!(expected.to_string(), raw);
            let json = serde_json::to_string(&expected).expect("serialize category");
            assert_eq!(json, format!("\"{raw}\""));
            let back: Category = serde_json::from_str(&json).expect("deserialize category");
            assert_eq!(back, expected);
        }
    }

    #[test]
    fn rejects_unknown_value() {
        assert_eq!("Food".parse::<Category>(), Err(ParseCategoryError));
        assert_eq!("".parse::<Category>(), Err(ParseCategoryError));
        assert_eq!("shop".parse::<Category>(), Err(ParseCategoryError));
    }
}
