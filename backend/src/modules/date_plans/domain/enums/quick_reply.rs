//! Quick replies of the place-picking chat (P35). Only the code is stored
//! and sent; the text lives in the frontend, so there is no free text.

code_enum! {
    /// One of the fixed chat replies.
    pub enum QuickReply / ParseQuickReplyError ("quick reply") {
        /// "Chỗ này xa quá".
        TooFar => "too_far",
        /// "Đắt quá nè".
        TooPricey => "too_pricey",
        /// "Đi chỗ khác nha".
        SomewhereElse => "somewhere_else",
        /// "Chỗ này được đó!".
        LooksGood => "looks_good",
        /// "Để mình xem thêm".
        LetMeLook => "let_me_look",
        /// "Để hôm khác đi chỗ này nha".
        NextTime => "next_time",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_reply_codes_round_trip() {
        let codes: Vec<&str> = QuickReply::ALL.iter().map(|q| q.as_str()).collect();
        assert_eq!(
            codes,
            [
                "too_far",
                "too_pricey",
                "somewhere_else",
                "looks_good",
                "let_me_look",
                "next_time"
            ]
        );
        for reply in QuickReply::ALL {
            assert_eq!(reply.as_str().parse::<QuickReply>(), Ok(*reply));
        }
        for unknown in ["", "TOO_FAR", "too far", "hello"] {
            assert_eq!(unknown.parse::<QuickReply>(), Err(ParseQuickReplyError));
        }
    }
}
