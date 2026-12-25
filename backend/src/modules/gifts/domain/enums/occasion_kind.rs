//! What an occasion is (P49): a holiday, the partner's birthday, the
//! couple's anniversary, one date plan, or a casual date. Also the occasion
//! tags of gift ideas (P56), used by the "fits the occasion" criterion of
//! gift selection (spec §7.4).

use std::fmt;
use std::str::FromStr;

use uuid::Uuid;

use super::holiday::Holiday;

/// The kind of an occasion. A plan occasion carries the plan id.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum OccasionKind {
    Holiday(Holiday),
    /// The partner's birthday, from the giver's own notes.
    Birthday,
    /// The couple's anniversary, while linked.
    Anniversary,
    /// One date plan the giver can see.
    Plan(Uuid),
    /// A casual date not tied to a plan, for one day.
    Casual,
}

impl OccasionKind {
    /// The key prefix: the holiday code, `birthday`, `anniversary`, `plan`
    /// or `casual`. Never contains a date or an id.
    pub fn name(self) -> &'static str {
        match self {
            Self::Holiday(holiday) => holiday.as_str(),
            Self::Birthday => "birthday",
            Self::Anniversary => "anniversary",
            Self::Plan(_) => "plan",
            Self::Casual => "casual",
        }
    }

    /// The gift-idea occasion tag of this kind: `Some` for a holiday, the
    /// birthday and the anniversary; `None` for a plan and a casual date.
    /// The application layer gives a plan that falls on a calendar
    /// occasion's day that occasion's tag (P49).
    pub fn tag(self) -> Option<OccasionTag> {
        match self {
            Self::Holiday(holiday) => Some(OccasionTag::Holiday(holiday)),
            Self::Birthday => Some(OccasionTag::Birthday),
            Self::Anniversary => Some(OccasionTag::Anniversary),
            Self::Plan(_) | Self::Casual => None,
        }
    }
}

/// Written by hand: a plan kind holds the plan id, part of the occasion key
/// that must not reach logs (P63), so only the name is printed.
impl fmt::Debug for OccasionKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// An occasion a gift idea suits (P56): the codes of the
/// `gift_ideas.occasions` column. Plans and casual dates have no tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OccasionTag {
    Holiday(Holiday),
    Birthday,
    Anniversary,
}

impl OccasionTag {
    /// Every tag, in the order of P56.
    pub const ALL: &'static [Self] = &[
        Self::Holiday(Holiday::Valentine),
        Self::Holiday(Holiday::WhiteValentine),
        Self::Holiday(Holiday::WomensDay),
        Self::Holiday(Holiday::VnWomensDay),
        Self::Holiday(Holiday::MensDay),
        Self::Holiday(Holiday::Christmas),
        Self::Holiday(Holiday::Qixi),
        Self::Birthday,
        Self::Anniversary,
    ];

    /// The stored code: the holiday code, `birthday` or `anniversary`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Holiday(holiday) => holiday.as_str(),
            Self::Birthday => "birthday",
            Self::Anniversary => "anniversary",
        }
    }
}

impl fmt::Display for OccasionTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Returned by `OccasionTag::from_str` for an unknown code.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unknown occasion tag")]
pub struct ParseOccasionTagError;

impl FromStr for OccasionTag {
    type Err = ParseOccasionTagError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .iter()
            .copied()
            .find(|tag| tag.as_str() == s)
            .ok_or(ParseOccasionTagError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn occasion_tag_codes_round_trip() {
        for tag in OccasionTag::ALL {
            assert_eq!(tag.as_str().parse::<OccasionTag>(), Ok(*tag));
            assert_eq!(tag.to_string(), tag.as_str());
        }
        let codes: Vec<&str> = OccasionTag::ALL.iter().map(|t| t.as_str()).collect();
        assert_eq!(
            codes,
            [
                "valentine",
                "white_valentine",
                "womens_day",
                "vn_womens_day",
                "mens_day",
                "christmas",
                "qixi",
                "birthday",
                "anniversary",
            ]
        );
        for unknown in ["plan", "casual", "Valentine", "halloween", ""] {
            assert_eq!(
                unknown.parse::<OccasionTag>(),
                Err(ParseOccasionTagError),
                "{unknown:?}"
            );
        }
    }

    #[test]
    fn occasion_kind_tag_for_every_kind() {
        for holiday in Holiday::ALL {
            assert_eq!(
                OccasionKind::Holiday(*holiday).tag(),
                Some(OccasionTag::Holiday(*holiday))
            );
        }
        assert_eq!(OccasionKind::Birthday.tag(), Some(OccasionTag::Birthday));
        assert_eq!(
            OccasionKind::Anniversary.tag(),
            Some(OccasionTag::Anniversary)
        );
        assert_eq!(OccasionKind::Plan(Uuid::nil()).tag(), None);
        assert_eq!(OccasionKind::Casual.tag(), None);
    }
}
