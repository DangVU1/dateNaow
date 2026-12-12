//! Request and response shapes for `/api/v1/couple` and
//! `/api/v1/note-prompts`. A linked user sees only the partner's email, the
//! link date, the anniversary and their own nickname for the partner: never
//! the partner's gender, the nickname the partner chose, or any other
//! module's data (P24, DECISIONS #34). None of these types derive `Debug`,
//! so an invite code or a nickname cannot end up in a log by accident.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::Validate;

use crate::modules::couples::application::get_my_couple::MyCouple;
use crate::modules::couples::application::set_partner_nickname::SetPartnerNicknameCommand;
use crate::modules::couples::application::update_anniversary::UpdateAnniversaryCommand;
use crate::modules::couples::domain::{CoupleView, NotePromptKind, OpenInvite};
use crate::shared::actor::Actor;
use crate::shared::error::{ApiError, FieldErrors};
use crate::shared::extract::double_option;

/// The actor's open invite code (P14).
#[derive(Serialize, ToSchema)]
pub struct InviteResponse {
    /// Canonical form, `MEO-` plus 6 characters.
    #[schema(example = "MEO-7K3QXD")]
    pub code: String,
    /// `{APP_BASE_URL}/link?code=MEO-XXXXXX`. Opening it never links on its
    /// own; the user presses "Liên kết".
    #[schema(example = "https://datenaow.example/link?code=MEO-7K3QXD")]
    pub link: String,
    /// 24 hours after the code was created.
    #[schema(value_type = String, format = DateTime)]
    pub expires_at: DateTime<Utc>,
}

impl InviteResponse {
    pub fn new(invite: OpenInvite, app_base_url: &str) -> Self {
        let code = invite.code.as_str().to_owned();
        Self {
            link: invite_link(app_base_url, &code),
            code,
            expires_at: invite.expires_at,
        }
    }
}

/// `{base}/link?code={code}`. The code has only `M`, `E`, `O`, `-` and
/// characters of the code alphabet, so it needs no URL encoding.
fn invite_link(app_base_url: &str, code: &str) -> String {
    format!("{}/link?code={code}", app_base_url.trim_end_matches('/'))
}

/// Body of `GET /api/v1/couple` (either form), and of `POST
/// /api/v1/couple/redeem`, `PATCH /api/v1/couple` and `PUT
/// /api/v1/couple/partner-nickname` (always `linked`).
#[derive(Serialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum CoupleResponse {
    /// Not linked.
    Single {
        /// The open invite code, or `null` when there is none.
        #[schema(required = true)]
        invite: Option<InviteResponse>,
    },
    /// Linked.
    Linked {
        #[schema(example = "bo@example.com")]
        partner_email: String,
        #[schema(value_type = String, format = DateTime)]
        linked_at: DateTime<Utc>,
        /// `null` when not set.
        #[schema(value_type = Option<String>, format = Date, required = true, example = "2024-02-14")]
        anniversary_on: Option<NaiveDate>,
        /// The caller's own private nickname for the partner, or `null`
        /// (the app shows "Người ấy"). Never the one the partner chose.
        #[schema(required = true, example = "Gấu")]
        partner_nickname: Option<String>,
    },
}

impl CoupleResponse {
    pub fn new(status: MyCouple, app_base_url: &str) -> Self {
        match status {
            MyCouple::Single { invite } => Self::Single {
                invite: invite.map(|invite| InviteResponse::new(invite, app_base_url)),
            },
            MyCouple::Linked(view) => view.into(),
        }
    }
}

impl From<CoupleView> for CoupleResponse {
    fn from(view: CoupleView) -> Self {
        Self::Linked {
            partner_email: view.partner_email.as_str().to_owned(),
            linked_at: view.linked_at,
            anniversary_on: view.anniversary_on,
            partner_nickname: view.partner_nickname.map(|n| n.into_string()),
        }
    }
}

/// Body of `POST /api/v1/couple/redeem`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RedeemRequest {
    /// As typed: case, spaces, dashes and the `MEO` prefix do not matter
    /// (`meo 7k3-qxd`). Over 64 characters is `invalid_format`; the length
    /// is checked by the use case after the attempt is counted, so it is not
    /// a `validator` rule here.
    #[schema(example = "meo 7k3-qxd")]
    pub code: String,
}

/// Body of `PATCH /api/v1/couple`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateCoupleRequest {
    /// Required, but may be `null` to clear it. `YYYY-MM-DD`, from
    /// 1950-01-01 up to today (Vietnam time).
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>, format = Date, required = true, example = "2024-02-14")]
    pub anniversary_on: Option<Option<NaiveDate>>,
}

impl UpdateCoupleRequest {
    /// A missing `anniversary_on` gives 422 `{"anniversary_on": ["required"]}`.
    pub fn into_command(self, actor: Actor) -> Result<UpdateAnniversaryCommand, ApiError> {
        let Some(anniversary_on) = self.anniversary_on else {
            let mut fields = FieldErrors::new();
            fields.insert("anniversary_on".to_owned(), vec!["required".to_owned()]);
            return Err(ApiError::Validation(fields));
        };
        Ok(UpdateAnniversaryCommand {
            actor,
            anniversary_on,
        })
    }
}

/// Body of `PUT /api/v1/couple/partner-nickname`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SetPartnerNicknameRequest {
    /// Required, but may be `null` to clear it. Cleaned like a note
    /// (spaces trimmed and collapsed); empty or blank also clears it. At most
    /// 30 characters after cleaning.
    #[serde(default, deserialize_with = "double_option")]
    #[schema(value_type = Option<String>, required = true, example = "Gấu")]
    pub nickname: Option<Option<String>>,
}

impl SetPartnerNicknameRequest {
    /// A missing `nickname` gives 422 `{"nickname": ["required"]}`.
    pub fn into_command(self, actor: Actor) -> Result<SetPartnerNicknameCommand, ApiError> {
        let Some(nickname) = self.nickname else {
            let mut fields = FieldErrors::new();
            fields.insert("nickname".to_owned(), vec!["required".to_owned()]);
            return Err(ApiError::Validation(fields));
        };
        Ok(SetPartnerNicknameCommand { actor, nickname })
    }
}

/// One of the cat's questions about the user's notes (P25).
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotePromptKindResponse {
    /// After unlinking: start over with notes and wishes?
    Refresh,
    /// After linking again: update notes and wishes?
    Update,
}

impl From<NotePromptKind> for NotePromptKindResponse {
    fn from(kind: NotePromptKind) -> Self {
        match kind {
            NotePromptKind::Refresh => Self::Refresh,
            NotePromptKind::Update => Self::Update,
        }
    }
}

/// Body of `GET /api/v1/note-prompts`.
#[derive(Serialize, ToSchema)]
pub struct NotePromptsResponse {
    /// The signed-in user's pending questions, `refresh` first; empty when
    /// there are none.
    #[schema(example = json!(["refresh", "update"]))]
    pub prompts: Vec<NotePromptKindResponse>,
}

impl From<Vec<NotePromptKind>> for NotePromptsResponse {
    fn from(kinds: Vec<NotePromptKind>) -> Self {
        Self {
            prompts: kinds.into_iter().map(Into::into).collect(),
        }
    }
}

/// Body of `POST /api/v1/note-prompts/{kind}/answer`.
#[derive(Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AnswerNotePromptRequest {
    /// "Có" (`true`) or "Không" (`false`). `true` to `refresh` permanently
    /// deletes the user's partner notes, partner birthday and wishes; the
    /// frontend asks for a second confirmation first (P25).
    pub accept: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_joins_base_url_and_code_without_double_slash() {
        for base in ["http://localhost:5173", "http://localhost:5173/"] {
            assert_eq!(
                invite_link(base, "MEO-7K3QXD"),
                "http://localhost:5173/link?code=MEO-7K3QXD"
            );
        }
    }
}
