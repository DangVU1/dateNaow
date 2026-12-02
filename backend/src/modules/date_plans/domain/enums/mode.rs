//! Plan modes (spec §6.5, P31).

code_enum! {
    /// How a plan is made.
    pub enum Mode / ParseModeError ("plan mode") {
        /// "Cùng chọn": both partners see the plan and pick a place in the
        /// chat. Needs an active couple when created.
        Together => "together",
        /// "Bất ngờ": only the creator sees the plan.
        Surprise => "surprise",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_codes_round_trip() {
        for mode in Mode::ALL {
            assert_eq!(mode.as_str().parse::<Mode>(), Ok(*mode));
        }
        assert_eq!(Mode::Together.as_str(), "together");
        assert_eq!(Mode::Surprise.to_string(), "surprise");
        assert_eq!("Together".parse::<Mode>(), Err(ParseModeError));
    }
}
