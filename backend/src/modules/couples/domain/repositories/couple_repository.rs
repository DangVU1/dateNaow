use std::fmt;
use std::future::Future;

use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

use crate::modules::couples::domain::{
    CoupleView, InviteCode, NotePromptKind, OpenInvite, PartnerNickname,
};

/// Boxed storage failure. Only its `Display` chain is ever printed.
pub type StorageError = Box<dyn std::error::Error + Send + Sync>;

#[derive(thiserror::Error)]
pub enum CoupleRepoError {
    /// The new code already exists (any invite, old ones included). The use
    /// case generates another code and tries again.
    #[error("invite code already exists")]
    CodeCollision,
    /// Another request created an open invite for the same user at the same
    /// time. The use case tries again.
    #[error("another invite was created concurrently")]
    ConcurrentReplace,
    /// The user is in an active couple, so a new invite makes no sense.
    #[error("user is already linked")]
    AlreadyLinked,
    /// Any storage failure. The source is kept for logs, never sent to clients.
    #[error("couple storage error")]
    Database(#[source] StorageError),
}

/// Why a code could not be redeemed.
#[derive(thiserror::Error)]
pub enum RedeemError {
    /// No such code, or it was used, revoked or expired, or its creator is
    /// already in a couple.
    #[error("invite code is invalid or expired")]
    InvalidOrExpired,
    /// The redeemer created this code.
    #[error("invite code belongs to the redeemer")]
    OwnCode,
    /// The redeemer is already in a couple.
    #[error("redeemer is already linked")]
    AlreadyLinked,
    #[error("couple storage error")]
    Database(#[source] StorageError),
}

/// Written by hand so `{:?}` never prints the `Debug` of a database error,
/// which can hold row values such as an invite code.
impl fmt::Debug for CoupleRepoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CodeCollision => f.write_str("CodeCollision"),
            Self::ConcurrentReplace => f.write_str("ConcurrentReplace"),
            Self::AlreadyLinked => f.write_str("AlreadyLinked"),
            Self::Database(error) => debug_database(f, error.as_ref()),
        }
    }
}

impl fmt::Debug for RedeemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOrExpired => f.write_str("InvalidOrExpired"),
            Self::OwnCode => f.write_str("OwnCode"),
            Self::AlreadyLinked => f.write_str("AlreadyLinked"),
            Self::Database(error) => debug_database(f, error.as_ref()),
        }
    }
}

impl From<CoupleRepoError> for RedeemError {
    /// Only storage failures are shared by both error types.
    fn from(error: CoupleRepoError) -> Self {
        match error {
            CoupleRepoError::Database(source) => Self::Database(source),
            other => Self::Database(Box::new(other)),
        }
    }
}

/// `Database("<display chain>")`, like `shared::error::display_chain`, which
/// the domain cannot import because that module depends on the HTTP layer.
fn debug_database(
    f: &mut fmt::Formatter<'_>,
    error: &(dyn std::error::Error + 'static),
) -> fmt::Result {
    let mut chain = error.to_string();
    let mut source = error.source();
    while let Some(inner) = source {
        chain.push_str(": ");
        chain.push_str(&inner.to_string());
        source = inner.source();
    }
    f.debug_tuple("Database").field(&chain).finish()
}

/// Storage of couples, invites and note prompts. Every write runs in one
/// transaction. Every function takes the signed-in user's id and only ever
/// returns that user's own couple, invite or prompts.
pub trait CoupleRepository: Send + Sync + 'static {
    /// The user's active couple, if any.
    fn active_couple(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<Option<CoupleView>, CoupleRepoError>> + Send;

    /// The user's invite that is not used, not revoked and expires after `now`.
    fn open_invite(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Option<OpenInvite>, CoupleRepoError>> + Send;

    /// Revokes the user's open invite, if any, and stores `code` as the new
    /// one. Fails with `CodeCollision` when `code` exists already and with
    /// `AlreadyLinked` when the user is in an active couple (checked under
    /// the user's row lock, so a redeem that links the user cannot slip in
    /// between), and with `ConcurrentReplace` when another request stored an
    /// open invite for
    /// this user at the same time.
    fn replace_invite(
        &self,
        user_id: Uuid,
        code: &InviteCode,
        now: DateTime<Utc>,
        expires_at: DateTime<Utc>,
    ) -> impl Future<Output = Result<OpenInvite, CoupleRepoError>> + Send;

    /// Links the redeemer with the code's creator: creates the couple, marks
    /// the code used, revokes every other open invite of both users and asks
    /// "update" of each of them who was linked before (P25).
    fn redeem(
        &self,
        code: &InviteCode,
        redeemer_id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<CoupleView, RedeemError>> + Send;

    /// Sets or clears the anniversary of the user's active couple. `None`
    /// when the user is not linked.
    fn set_anniversary(
        &self,
        user_id: Uuid,
        anniversary_on: Option<NaiveDate>,
    ) -> impl Future<Output = Result<Option<CoupleView>, CoupleRepoError>> + Send;

    /// Sets or clears (`None`) the user's own nickname for the partner, in
    /// the user's own row of the active couple only (DECISIONS #34). `None`
    /// when the user is not linked; otherwise the couple as the user sees it
    /// afterwards.
    fn set_partner_nickname(
        &self,
        user_id: Uuid,
        nickname: Option<&PartnerNickname>,
    ) -> impl Future<Output = Result<Option<CoupleView>, CoupleRepoError>> + Send;

    /// The user's own nickname for the partner in `couple_id`, only while the
    /// user is still an active member of that couple. `None` when there is
    /// none, when the user left that couple or was never in it.
    fn nickname_for_partner(
        &self,
        user_id: Uuid,
        couple_id: Uuid,
    ) -> impl Future<Output = Result<Option<PartnerNickname>, CoupleRepoError>> + Send;

    /// Ends the user's active couple for both members (clearing both
    /// members' partner nicknames, DECISIONS #34), gives both a
    /// "refresh" prompt, drops their "update" prompt (P25) and, in the same
    /// transaction, cancels the couple's upcoming date plans (P41) and
    /// deletes both members' gift occasion states (P62). `None`
    /// when the user is not linked; otherwise the ids of the cancelled
    /// plans, possibly none.
    fn unlink(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> impl Future<Output = Result<Option<Vec<Uuid>>, CoupleRepoError>> + Send;

    /// The user's pending prompts, `Refresh` first.
    fn list_prompts(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<Vec<NotePromptKind>, CoupleRepoError>> + Send;

    /// `false` when the user had no such prompt.
    fn delete_prompt(
        &self,
        user_id: Uuid,
        kind: NotePromptKind,
    ) -> impl Future<Output = Result<bool, CoupleRepoError>> + Send;

    /// "Yes" to the "refresh" prompt (P25, P29): in one transaction, deletes
    /// the prompt and, only when it was pending, the user's own partner
    /// notes, partner birthday and wishes, the user's birthday occasion
    /// states (DECISIONS #63), and the chosen-gift history of the couples
    /// the user left and of the user's unlinked time (P62).
    /// `false` when no "refresh" prompt was pending; nothing is deleted
    /// then. Of two concurrent calls only one deletes the prompt, so only
    /// one wipes.
    fn refresh_notes(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<bool, CoupleRepoError>> + Send;

    /// `(couple_id, partner_id)` of the user's active couple, for plans 3
    /// and 4.
    fn partner_of(
        &self,
        user_id: Uuid,
    ) -> impl Future<Output = Result<Option<(Uuid, Uuid)>, CoupleRepoError>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, thiserror::Error)]
    #[error("duplicate key value violates unique constraint")]
    struct Outer(#[source] Inner);

    /// Stands in for a database error whose `Debug` holds row values.
    #[derive(thiserror::Error)]
    #[error("inner")]
    struct Inner;

    impl fmt::Debug for Inner {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("Key (code)=(MEO-7K3QXD)")
        }
    }

    #[test]
    fn debug_prints_only_the_display_chain() {
        let repo = format!("{:?}", CoupleRepoError::Database(Box::new(Outer(Inner))));
        let redeem = format!("{:?}", RedeemError::Database(Box::new(Outer(Inner))));
        for debug in [repo, redeem] {
            assert_eq!(
                debug,
                r#"Database("duplicate key value violates unique constraint: inner")"#
            );
            assert!(!debug.contains("MEO-"), "{debug}");
        }
    }
}
