//! Use case: remove the partner's birthday from the actor's own
//! "Về người ấy". Succeeds also when none was set.

mod command;
mod handler;

pub use command::ClearPartnerBirthdayCommand;
pub use handler::ClearPartnerBirthdayHandler;
