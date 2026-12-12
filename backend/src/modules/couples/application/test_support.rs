//! Hand-written fakes and helpers for the couples use-case unit tests.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

use crate::modules::auth::domain::{AttemptRepoError, AttemptRepository};
use crate::modules::couples::application::DatePlanEvents;
use crate::modules::couples::domain::{
    CoupleRepoError, CoupleRepository, CoupleView, InviteCode, NotePromptKind, OpenInvite,
    PartnerNickname, RedeemError,
};
use crate::modules::users::domain::Email;
use crate::shared::actor::{Actor, Role};
use crate::shared::clock::Clock;

pub const AN: Uuid = Uuid::from_u128(0x0A);
pub const BO: Uuid = Uuid::from_u128(0x0B);
pub const COUPLE: Uuid = Uuid::from_u128(0xC0);

pub fn user(id: Uuid) -> Actor {
    Actor {
        user_id: id,
        role: Role::User,
    }
}

pub fn t0() -> DateTime<Utc> {
    "2026-11-25T09:00:00Z".parse().expect("valid timestamp")
}

/// A clock stuck at one instant.
pub struct FixedClock(pub DateTime<Utc>);

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        self.0
    }
}

pub fn clock_at(now: DateTime<Utc>) -> Arc<dyn Clock> {
    Arc::new(FixedClock(now))
}

/// An's couple with Bo, as An sees it.
pub fn an_with_bo() -> CoupleView {
    CoupleView {
        couple_id: COUPLE,
        partner_id: BO,
        partner_email: Email::parse("bo@example.com").expect("valid email"),
        linked_at: t0(),
        anniversary_on: None,
        partner_nickname: None,
    }
}

/// The same couple as Bo sees it: the partner is An.
pub fn bo_with_an() -> CoupleView {
    CoupleView {
        partner_id: AN,
        partner_email: Email::parse("an@example.com").expect("valid email"),
        ..an_with_bo()
    }
}

/// One call to the fake, with the user id it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    ActiveCouple(Uuid),
    OpenInvite(Uuid),
    ReplaceInvite(Uuid),
    Redeem(Uuid),
    SetAnniversary(Uuid, Option<NaiveDate>),
    /// The cleaned nickname that reached storage.
    SetPartnerNickname(Uuid, Option<String>),
    /// `(user_id, couple_id)`.
    NicknameForPartner(Uuid, Uuid),
    Unlink(Uuid),
    ListPrompts(Uuid),
    DeletePrompt(Uuid, NotePromptKind),
    RefreshNotes(Uuid),
    PartnerOf(Uuid),
}

/// A couples repository for one user's point of view: the test sets the
/// couple and the invite it returns, and scripts `replace_invite` errors.
#[derive(Default)]
pub struct FakeCouples {
    couple: Mutex<Option<CoupleView>>,
    invite: Mutex<Option<OpenInvite>>,
    /// Errors `replace_invite` returns, one per call, before it succeeds.
    replace_errors: Mutex<VecDeque<CoupleRepoError>>,
    /// Pending note prompts of every user, in insertion order.
    prompts: Mutex<Vec<(Uuid, NotePromptKind)>>,
    /// Users whose notes, birthday and wishes `refresh_notes` deleted.
    wiped: Mutex<Vec<Uuid>>,
    /// Date plans `unlink` reports as cancelled when the user was linked.
    cancelled_plans: Mutex<Vec<Uuid>>,
    calls: Mutex<Vec<Call>>,
}

impl FakeCouples {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn linked(view: CoupleView) -> Arc<Self> {
        let fake = Self::default();
        *fake.couple.lock().expect("couple mutex") = Some(view);
        Arc::new(fake)
    }

    /// Replaces the couple the fake returns (`None`: single).
    pub fn set_couple(&self, view: Option<CoupleView>) {
        *self.couple.lock().expect("couple mutex") = view;
    }

    pub fn set_invite(&self, invite: OpenInvite) {
        *self.invite.lock().expect("invite mutex") = Some(invite);
    }

    pub fn script_replace_errors(&self, errors: impl IntoIterator<Item = CoupleRepoError>) {
        self.replace_errors
            .lock()
            .expect("errors mutex")
            .extend(errors);
    }

    /// The plan ids the next successful `unlink` returns.
    pub fn set_cancelled_plans(&self, plans: Vec<Uuid>) {
        *self.cancelled_plans.lock().expect("plans mutex") = plans;
    }

    pub fn add_prompt(&self, user_id: Uuid, kind: NotePromptKind) {
        self.prompts
            .lock()
            .expect("prompts mutex")
            .push((user_id, kind));
    }

    /// Pending prompts of every user.
    pub fn prompts(&self) -> Vec<(Uuid, NotePromptKind)> {
        self.prompts.lock().expect("prompts mutex").clone()
    }

    /// Users whose data `refresh_notes` deleted, in call order.
    pub fn wiped(&self) -> Vec<Uuid> {
        self.wiped.lock().expect("wiped mutex").clone()
    }

    /// Removes the prompt; `false` when it was not pending.
    fn take_prompt(&self, user_id: Uuid, kind: NotePromptKind) -> bool {
        let mut prompts = self.prompts.lock().expect("prompts mutex");
        let before = prompts.len();
        prompts.retain(|prompt| *prompt != (user_id, kind));
        prompts.len() < before
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().expect("calls mutex").clone()
    }

    fn log(&self, call: Call) {
        self.calls.lock().expect("calls mutex").push(call);
    }

    fn couple(&self) -> Option<CoupleView> {
        self.couple.lock().expect("couple mutex").clone()
    }
}

impl CoupleRepository for Arc<FakeCouples> {
    async fn active_couple(&self, user_id: Uuid) -> Result<Option<CoupleView>, CoupleRepoError> {
        self.log(Call::ActiveCouple(user_id));
        Ok(self.couple())
    }

    async fn open_invite(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Option<OpenInvite>, CoupleRepoError> {
        self.log(Call::OpenInvite(user_id));
        Ok(self
            .invite
            .lock()
            .expect("invite mutex")
            .clone()
            .filter(|invite| invite.expires_at > now))
    }

    async fn replace_invite(
        &self,
        user_id: Uuid,
        code: &InviteCode,
        _now: DateTime<Utc>,
        expires_at: DateTime<Utc>,
    ) -> Result<OpenInvite, CoupleRepoError> {
        self.log(Call::ReplaceInvite(user_id));
        if let Some(error) = self
            .replace_errors
            .lock()
            .expect("errors mutex")
            .pop_front()
        {
            return Err(error);
        }
        if self.couple().is_some() {
            return Err(CoupleRepoError::AlreadyLinked);
        }
        let invite = OpenInvite {
            code: code.clone(),
            expires_at,
        };
        self.set_invite(invite.clone());
        Ok(invite)
    }

    async fn redeem(
        &self,
        _code: &InviteCode,
        redeemer_id: Uuid,
        _now: DateTime<Utc>,
    ) -> Result<CoupleView, RedeemError> {
        self.log(Call::Redeem(redeemer_id));
        if self.couple().is_some() {
            return Err(RedeemError::AlreadyLinked);
        }
        // Every code in this fake is An's, so the redeemer sees An as the
        // partner.
        let view = bo_with_an();
        *self.couple.lock().expect("couple mutex") = Some(view.clone());
        Ok(view)
    }

    async fn set_anniversary(
        &self,
        user_id: Uuid,
        anniversary_on: Option<NaiveDate>,
    ) -> Result<Option<CoupleView>, CoupleRepoError> {
        self.log(Call::SetAnniversary(user_id, anniversary_on));
        let mut couple = self.couple.lock().expect("couple mutex");
        Ok(couple.as_mut().map(|view| {
            view.anniversary_on = anniversary_on;
            view.clone()
        }))
    }

    async fn set_partner_nickname(
        &self,
        user_id: Uuid,
        nickname: Option<&PartnerNickname>,
    ) -> Result<Option<CoupleView>, CoupleRepoError> {
        self.log(Call::SetPartnerNickname(
            user_id,
            nickname.map(|n| n.as_str().to_owned()),
        ));
        let mut couple = self.couple.lock().expect("couple mutex");
        Ok(couple.as_mut().map(|view| {
            view.partner_nickname = nickname.cloned();
            view.clone()
        }))
    }

    /// The nickname of the couple this fake holds, when `couple_id` is that
    /// couple's id: the fake has a single active couple and no history.
    async fn nickname_for_partner(
        &self,
        user_id: Uuid,
        couple_id: Uuid,
    ) -> Result<Option<PartnerNickname>, CoupleRepoError> {
        self.log(Call::NicknameForPartner(user_id, couple_id));
        Ok(self
            .couple()
            .filter(|view| view.couple_id == couple_id)
            .and_then(|view| view.partner_nickname))
    }

    async fn unlink(
        &self,
        user_id: Uuid,
        _now: DateTime<Utc>,
    ) -> Result<Option<Vec<Uuid>>, CoupleRepoError> {
        self.log(Call::Unlink(user_id));
        let was_linked = self.couple.lock().expect("couple mutex").take().is_some();
        Ok(was_linked.then(|| self.cancelled_plans.lock().expect("plans mutex").clone()))
    }

    async fn list_prompts(&self, user_id: Uuid) -> Result<Vec<NotePromptKind>, CoupleRepoError> {
        self.log(Call::ListPrompts(user_id));
        let mut kinds: Vec<NotePromptKind> = self
            .prompts()
            .into_iter()
            .filter(|(id, _)| *id == user_id)
            .map(|(_, kind)| kind)
            .collect();
        kinds.sort_by_key(|kind| *kind != NotePromptKind::Refresh);
        Ok(kinds)
    }

    async fn delete_prompt(
        &self,
        user_id: Uuid,
        kind: NotePromptKind,
    ) -> Result<bool, CoupleRepoError> {
        self.log(Call::DeletePrompt(user_id, kind));
        Ok(self.take_prompt(user_id, kind))
    }

    async fn refresh_notes(&self, user_id: Uuid) -> Result<bool, CoupleRepoError> {
        self.log(Call::RefreshNotes(user_id));
        if !self.take_prompt(user_id, NotePromptKind::Refresh) {
            return Ok(false);
        }
        self.wiped.lock().expect("wiped mutex").push(user_id);
        Ok(true)
    }

    async fn partner_of(&self, user_id: Uuid) -> Result<Option<(Uuid, Uuid)>, CoupleRepoError> {
        self.log(Call::PartnerOf(user_id));
        Ok(self.couple().map(|view| (view.couple_id, view.partner_id)))
    }
}

/// Records every `plans_cancelled` call together with the calls the
/// couples fake had received at that moment, so a test can check that the
/// notification came after the repository's unlink.
pub struct RecordingDatePlanEvents {
    couples: Arc<FakeCouples>,
    notified: Mutex<Vec<(Vec<Uuid>, Vec<Call>)>>,
}

impl RecordingDatePlanEvents {
    pub fn watching(couples: Arc<FakeCouples>) -> Arc<Self> {
        Arc::new(Self {
            couples,
            notified: Mutex::new(Vec::new()),
        })
    }

    /// `(plan ids, repository calls made before this notification)`.
    pub fn notified(&self) -> Vec<(Vec<Uuid>, Vec<Call>)> {
        self.notified.lock().expect("notified mutex").clone()
    }
}

impl DatePlanEvents for RecordingDatePlanEvents {
    fn plans_cancelled(&self, plan_ids: &[Uuid]) {
        let calls = self.couples.calls();
        self.notified
            .lock()
            .expect("notified mutex")
            .push((plan_ids.to_vec(), calls));
    }
}

/// `(id, key_hash, attempted_at)`.
type AttemptRow = (i64, [u8; 32], DateTime<Utc>);

/// Attempt counters in memory.
#[derive(Default)]
pub struct FakeAttempts {
    rows: Mutex<Vec<AttemptRow>>,
    next_id: AtomicI64,
}

impl FakeAttempts {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Number of recorded attempts, all keys together.
    pub fn recorded(&self) -> usize {
        self.rows.lock().expect("rows mutex").len()
    }
}

impl AttemptRepository for Arc<FakeAttempts> {
    async fn record(&self, key_hash: [u8; 32], at: DateTime<Utc>) -> Result<i64, AttemptRepoError> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        self.rows
            .lock()
            .expect("rows mutex")
            .push((id, key_hash, at));
        Ok(id)
    }

    async fn count_since(
        &self,
        key_hash: [u8; 32],
        since: DateTime<Utc>,
    ) -> Result<i64, AttemptRepoError> {
        let rows = self.rows.lock().expect("rows mutex");
        let n = rows
            .iter()
            .filter(|(_, k, at)| *k == key_hash && *at > since)
            .count();
        Ok(i64::try_from(n).expect("few rows"))
    }

    async fn delete_by_id(&self, id: i64) -> Result<(), AttemptRepoError> {
        self.rows
            .lock()
            .expect("rows mutex")
            .retain(|(i, _, _)| *i != id);
        Ok(())
    }

    async fn clear(&self, key_hash: [u8; 32]) -> Result<(), AttemptRepoError> {
        self.rows
            .lock()
            .expect("rows mutex")
            .retain(|(_, k, _)| *k != key_hash);
        Ok(())
    }

    async fn delete_older_than(&self, before: DateTime<Utc>) -> Result<(), AttemptRepoError> {
        self.rows
            .lock()
            .expect("rows mutex")
            .retain(|(_, _, at)| *at >= before);
        Ok(())
    }
}
