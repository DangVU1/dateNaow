//! Internal use case (no HTTP route): the user's own nickname for the
//! partner in one couple, for the chat bar of a together date plan
//! (`partner_label`, plan 3 Task 10, DECISIONS #34).

mod handler;

pub use handler::GetMyNicknameForPartnerHandler;
