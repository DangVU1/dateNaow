//! Use case: set or replace the partner's birthday in the actor's own
//! "Về người ấy" (P22).

mod command;
mod handler;

pub use command::SetPartnerBirthdayCommand;
pub use handler::SetPartnerBirthdayHandler;
