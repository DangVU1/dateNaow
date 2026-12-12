//! Couples domain: invite codes, the couple as one member sees it, note
//! prompts and the repository contract. No dependency on Axum, SQLx or HTTP.

pub mod entities {
    pub mod couple;
    pub mod invite;
}
pub mod enums {
    pub mod note_prompt_kind;
}
pub mod repositories {
    pub mod couple_repository;
}
pub mod value_objects {
    pub mod invite_code;
    pub mod partner_nickname;
}

pub use entities::couple::CoupleView;
pub use entities::invite::OpenInvite;
pub use enums::note_prompt_kind::{NotePromptKind, ParseNotePromptKindError};
pub use repositories::couple_repository::{
    CoupleRepoError, CoupleRepository, RedeemError, StorageError,
};
pub use value_objects::invite_code::{
    INVITE_CODE_CHARS, InvalidInviteCode, InviteCode, InviteCodeGenerationError,
};
pub use value_objects::partner_nickname::{MAX_NICKNAME_CHARS, NicknameTooLong, PartnerNickname};
