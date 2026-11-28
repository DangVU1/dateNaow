use crate::modules::couples::domain::NotePromptKind;
use crate::shared::actor::Actor;

#[derive(Debug, Clone, Copy)]
pub struct AnswerNotePromptCommand {
    pub actor: Actor,
    pub kind: NotePromptKind,
    /// "Có" (`true`) or "Không" (`false`).
    pub accept: bool,
}
