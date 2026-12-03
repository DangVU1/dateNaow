//! Use case: cancel an upcoming plan (P31). It stays as history, labelled
//! "Đã hủy".

mod command;
mod handler;

pub use command::CancelPlanCommand;
pub use handler::CancelPlanHandler;
