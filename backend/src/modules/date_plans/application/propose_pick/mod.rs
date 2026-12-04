//! Use case: propose a place card of a together plan's chat ("Chọn chỗ
//! này"); at most one pick per plan is pending (P36).

mod command;
mod handler;

pub use command::ProposePickCommand;
pub use handler::ProposePickHandler;
