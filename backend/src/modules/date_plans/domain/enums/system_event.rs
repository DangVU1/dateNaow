//! System lines of the chat (P35). The line records who acted (its author),
//! so each partner reads it from their own side ("Bạn đã đổi giờ hẹn" /
//! "Người ấy đã đổi giờ hẹn").

code_enum! {
    /// What happened.
    pub enum SystemEvent / ParseSystemEventError ("system event") {
        /// The start time changed.
        TimeChanged => "time_changed",
        /// The outing budget changed.
        BudgetChanged => "budget_changed",
        /// The partner declined a pick (✕).
        PickDeclined => "pick_declined",
        /// The proposer withdrew a pick.
        PickWithdrawn => "pick_withdrawn",
        /// The partner accepted a pick (♥): "Chốt kèo!".
        Confirmed => "confirmed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_event_codes_round_trip() {
        for event in SystemEvent::ALL {
            assert_eq!(event.as_str().parse::<SystemEvent>(), Ok(*event));
        }
        assert_eq!(SystemEvent::PickDeclined.as_str(), "pick_declined");
        assert_eq!(
            "cancelled".parse::<SystemEvent>(),
            Err(ParseSystemEventError)
        );
    }
}
