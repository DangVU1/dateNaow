//! Why a gift is suggested (P55): the main criterion of its score. The
//! frontend builds the cat's sentence from this code; the server never
//! sends a sentence.

code_enum! {
    /// The main reason of a suggestion: the criterion that added the most
    /// points (ties: very wanted, then liked tag, then occasion, then price).
    pub enum ReasonKind / ParseReasonKindError ("reason kind") {
        /// The partner wrote "rất muốn" (wishes only).
        VeryWanted => "very_wanted",
        /// A tag the giver noted the partner likes; the tag travels with it.
        LikedTag => "liked_tag",
        /// The gift suits the occasion.
        Occasion => "occasion",
        /// The price fits the budget; also the default when no criterion
        /// added points.
        BudgetFit => "budget_fit",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reason_kind_codes_round_trip() {
        for kind in ReasonKind::ALL {
            assert_eq!(kind.as_str().parse::<ReasonKind>(), Ok(*kind));
            assert_eq!(kind.to_string(), kind.as_str());
        }
        let codes: Vec<&str> = ReasonKind::ALL.iter().map(|k| k.as_str()).collect();
        assert_eq!(
            codes,
            ["very_wanted", "liked_tag", "occasion", "budget_fit"]
        );
        assert_eq!(
            "VeryWanted".parse::<ReasonKind>(),
            Err(ParseReasonKindError)
        );
        assert_eq!("price".parse::<ReasonKind>(), Err(ParseReasonKindError));
        assert_eq!("".parse::<ReasonKind>(), Err(ParseReasonKindError));
    }
}
