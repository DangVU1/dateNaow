//! The user's answer for one occasion (P50, P51, P59): the codes of the
//! `gift_occasions.answer` column. "Không" to a reminder is not an answer:
//! it is stored apart, as `dismissed_at`.

code_enum! {
    /// What the user answered the cat for one occasion.
    pub enum GiftAnswer / ParseGiftAnswerError ("gift answer") {
        /// "Chốt món này": the gift being shown is chosen and goes to the
        /// history.
        Chosen => "chosen",
        /// "Mình tự lo quà rồi".
        OwnGift => "self",
        /// "Không tặng quà lần này".
        NoGift => "none",
        /// "Sẵn sàng rồi" to a late reminder.
        Ready => "ready",
    }
}

impl GiftAnswer {
    /// Whether the cat stops suggesting gifts for the occasion (P51):
    /// chosen, own gift or no gift. "Ready" only answers a reminder.
    pub fn ends_suggestions(self) -> bool {
        match self {
            Self::Chosen | Self::OwnGift | Self::NoGift => true,
            Self::Ready => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gift_answer_codes_round_trip() {
        for answer in GiftAnswer::ALL {
            assert_eq!(answer.as_str().parse::<GiftAnswer>(), Ok(*answer));
            assert_eq!(answer.to_string(), answer.as_str());
        }
        let codes: Vec<&str> = GiftAnswer::ALL.iter().map(|a| a.as_str()).collect();
        assert_eq!(codes, ["chosen", "self", "none", "ready"]);
        for unknown in ["dismiss", "own_gift", "no_gift", "Chosen", ""] {
            assert_eq!(
                unknown.parse::<GiftAnswer>(),
                Err(ParseGiftAnswerError),
                "{unknown:?}"
            );
        }
    }

    #[test]
    fn only_ready_keeps_suggestions_going() {
        assert!(GiftAnswer::Chosen.ends_suggestions());
        assert!(GiftAnswer::OwnGift.ends_suggestions());
        assert!(GiftAnswer::NoGift.ends_suggestions());
        assert!(!GiftAnswer::Ready.ends_suggestions());
    }
}
