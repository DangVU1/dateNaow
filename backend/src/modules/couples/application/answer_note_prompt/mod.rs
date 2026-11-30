//! Use case: the actor answers one of the cat's note prompts (P25). "Yes"
//! to `refresh` deletes the actor's partner notes, partner birthday and
//! wishes; every other answer only removes the prompt.

mod command;
mod handler;

pub use command::AnswerNotePromptCommand;
pub use handler::AnswerNotePromptHandler;
