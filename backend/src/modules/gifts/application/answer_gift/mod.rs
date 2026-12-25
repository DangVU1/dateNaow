//! Use case: the user's answer to the cat for an occasion (P50-P53, P59):
//! "Chốt món này" (`chosen`, the gift being shown, never a gift id from the
//! client), "Mình tự lo quà rồi" (`self`), "Không tặng quà lần này"
//! (`none`), and the reminder answers "Không" (`dismiss`) and "Sẵn sàng
//! rồi" (`ready`), which only calendar occasions have. Private to the
//! user: the partner never learns any of it, and nothing is sent on the
//! plan's WebSocket (P63).

mod command;
mod handler;

pub use command::AnswerGiftCommand;
pub use handler::AnswerGiftHandler;
