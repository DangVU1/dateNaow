//! Hand-written fakes for the date plan use-case unit tests: an in-memory
//! `DatePlanRepository` that applies the same visibility and "open plan"
//! rules as the PostgreSQL one, an attempt store, a settable clock and a
//! `PlanEvents` that records every call.

use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Duration, SubsecRound, Utc};
use uuid::Uuid;

use crate::modules::auth::domain::{AttemptRepoError, AttemptRepository};
use crate::modules::date_plans::application::PlanEvents;
use crate::modules::date_plans::domain::{
    Budget, CancelOutcome, CancelReason, ChatItem, DatePlan, DatePlanRepoError, DatePlanRepository,
    GiftPlan, ItemContent, ItemKind, ListScope, LocationFlags, MAX_ITEMS_PER_PLAN, Mode,
    NewDatePlan, Phase, Pick, PickStatus, PlanChanges, PlanListEntry, PlanLocation, PlanStatus,
    SystemEvent, UpdateOutcome, UserLocation, Viewer, visibility,
};
use crate::shared::actor::{Actor, Role};
use crate::shared::clock::Clock;
use crate::shared::pagination::Page;

pub const AN: Uuid = Uuid::from_u128(0x0A);
pub const BINH: Uuid = Uuid::from_u128(0x0B);
pub const CHI: Uuid = Uuid::from_u128(0x0C);

pub fn user(id: Uuid) -> Actor {
    Actor {
        user_id: id,
        role: Role::User,
    }
}

pub fn admin(id: Uuid) -> Actor {
    Actor {
        user_id: id,
        role: Role::Admin,
    }
}

/// "Now" of the unit tests: 2026-12-10T12:00:00Z.
pub fn t0() -> DateTime<Utc> {
    "2026-12-10T12:00:00Z".parse().expect("valid timestamp")
}

/// A clock the test can move.
pub struct FakeClock(Mutex<DateTime<Utc>>);

impl FakeClock {
    pub fn at(now: DateTime<Utc>) -> Arc<Self> {
        Arc::new(Self(Mutex::new(now)))
    }

    pub fn advance(&self, by: Duration) {
        *self.0.lock().expect("clock mutex") += by;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().expect("clock mutex")
    }
}

/// One `PlanEvents` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Changed(Uuid),
    Cancelled(Vec<Uuid>),
}

/// Records every `PlanEvents` call, in order.
#[derive(Default)]
pub struct RecordingPlanEvents(Mutex<Vec<Event>>);

impl RecordingPlanEvents {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn events(&self) -> Vec<Event> {
        self.0.lock().expect("events mutex").clone()
    }
}

impl PlanEvents for RecordingPlanEvents {
    fn changed(&self, plan_id: Uuid) {
        self.0
            .lock()
            .expect("events mutex")
            .push(Event::Changed(plan_id));
    }

    fn cancelled(&self, plan_ids: &[Uuid]) {
        self.0
            .lock()
            .expect("events mutex")
            .push(Event::Cancelled(plan_ids.to_vec()));
    }
}

/// `(id, key_hash, attempted_at)`.
type AttemptRow = (i64, [u8; 32], DateTime<Utc>);

/// An in-memory attempt store, like `couples::application::test_support`.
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

/// One write that reached the fake, with the plan it was for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Write {
    Create,
    Update(Uuid),
    Cancel(Uuid),
    SetGiftBudget(Uuid),
    UpsertLocation(Uuid),
    AddItem(Uuid),
    ProposePick(Uuid),
    RespondPick(Uuid),
    WithdrawPick(Uuid),
    ConfirmSurprise(Uuid),
}

struct Couple {
    id: Uuid,
    members: Vec<Uuid>,
    alive: bool,
}

#[derive(Default)]
struct State {
    plans: Vec<DatePlan>,
    /// `created_at` of each plan: the `now` given to `create`.
    created: HashMap<Uuid, DateTime<Utc>>,
    couples: Vec<Couple>,
    gifts: HashMap<(Uuid, Uuid), Budget>,
    locations: HashMap<(Uuid, Uuid), PlanLocation>,
    items: Vec<ChatItem>,
    picks: Vec<Pick>,
    writes: Vec<Write>,
    next_id: u128,
}

impl State {
    fn new_id(&mut self) -> Uuid {
        self.next_id += 1;
        Uuid::from_u128(0x1000 + self.next_id)
    }

    fn active_couple(&self, user_id: Uuid) -> Option<Uuid> {
        self.couples
            .iter()
            .find(|c| c.alive && c.members.contains(&user_id))
            .map(|c| c.id)
    }

    fn member(&self, couple_id: Option<Uuid>, user_id: Uuid) -> bool {
        self.couples
            .iter()
            .any(|c| Some(c.id) == couple_id && c.members.contains(&user_id))
    }

    fn couple_alive(&self, couple_id: Option<Uuid>) -> bool {
        self.couples
            .iter()
            .any(|c| Some(c.id) == couple_id && c.alive)
    }

    fn visible(&self, plan_id: Uuid, user_id: Uuid) -> Option<(DatePlan, Viewer)> {
        let plan = self.plans.iter().find(|p| p.id == plan_id)?;
        let viewer = visibility(plan, user_id, self.member(plan.couple_id, user_id))?;
        Some((plan.clone(), viewer))
    }

    /// The plan for a write: visible, upcoming, and (together) linked.
    fn open(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<DatePlan, DatePlanRepoError> {
        let (plan, _) = self
            .visible(plan_id, user_id)
            .ok_or(DatePlanRepoError::NotFound)?;
        let unlinked = plan.mode == Mode::Together && !self.couple_alive(plan.couple_id);
        if plan.phase(now) != Phase::Upcoming || unlinked {
            return Err(DatePlanRepoError::Closed);
        }
        Ok(plan)
    }

    /// `plan` as gift suggestions read it, with `user_id`'s own budget.
    fn gift_plan(&self, plan: &DatePlan, user_id: Uuid) -> GiftPlan {
        GiftPlan {
            plan_id: plan.id,
            mode: plan.mode,
            couple_id: plan.couple_id,
            starts_at: plan.starts_at,
            created_at: self.created[&plan.id],
            status: plan.status,
            my_gift_budget_vnd: self.gifts.get(&(plan.id, user_id)).map(|b| b.vnd()),
        }
    }

    fn plan_mut(&mut self, plan_id: Uuid) -> &mut DatePlan {
        self.plans
            .iter_mut()
            .find(|p| p.id == plan_id)
            .expect("plan exists")
    }

    fn add_system_line(
        &mut self,
        plan_id: Uuid,
        author: Uuid,
        event: SystemEvent,
        now: DateTime<Utc>,
    ) {
        self.push_line(plan_id, author, ItemContent::System(event), now);
    }

    /// Adds a line with the next `seq` (no merging of system lines: the
    /// unit tests do not depend on it).
    fn push_line(
        &mut self,
        plan_id: Uuid,
        author: Uuid,
        content: ItemContent,
        now: DateTime<Utc>,
    ) -> ChatItem {
        let seq = self.items.iter().filter(|i| i.plan_id == plan_id).count();
        let id = self.new_id();
        let item = ChatItem {
            id,
            plan_id,
            seq: i32::try_from(seq).expect("few lines") + 1,
            author_id: Some(author),
            content,
            created_at: now,
        };
        self.items.push(item.clone());
        item
    }

    /// A user line, refused at `MAX_ITEMS_PER_PLAN` lines (P35).
    fn push_user_line(
        &mut self,
        plan_id: Uuid,
        author: Uuid,
        content: &ItemContent,
        now: DateTime<Utc>,
    ) -> Result<ChatItem, DatePlanRepoError> {
        let lines = self.items.iter().filter(|i| i.plan_id == plan_id).count();
        if i64::try_from(lines).expect("few lines") >= MAX_ITEMS_PER_PLAN {
            return Err(DatePlanRepoError::LimitReached);
        }
        Ok(self.push_line(plan_id, author, content.clone(), now))
    }

    /// The plan for a chat write: open and in `mode`.
    fn open_in_mode(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        mode: Mode,
        now: DateTime<Utc>,
    ) -> Result<DatePlan, DatePlanRepoError> {
        let plan = self.open(plan_id, user_id, now)?;
        if plan.mode != mode {
            return Err(DatePlanRepoError::WrongMode);
        }
        Ok(plan)
    }

    /// Pending pick `pick_id` of plan `plan_id`, by index.
    fn pending_index(&self, plan_id: Uuid, pick_id: Uuid) -> Option<usize> {
        self.picks.iter().position(|p| {
            p.id == pick_id && p.plan_id == plan_id && p.status == PickStatus::Pending
        })
    }

    fn resolve(&mut self, index: usize, status: PickStatus, now: DateTime<Utc>) -> Pick {
        let pick = &mut self.picks[index];
        pick.status = status;
        pick.resolved_at = Some(now);
        pick.clone()
    }
}

/// An in-memory `DatePlanRepository` for the date plan use cases. Catalogue
/// places are taken as visible (place availability is covered by the
/// PostgreSQL tests); `delete_stale_locations` is not used and panics.
#[derive(Default)]
pub struct FakeDatePlans(Mutex<State>);

impl FakeDatePlans {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().expect("state mutex")
    }

    /// Links `a` and `b` in a new couple.
    pub fn link(&self, a: Uuid, b: Uuid) -> Uuid {
        let mut state = self.state();
        let id = state.new_id();
        state.couples.push(Couple {
            id,
            members: vec![a, b],
            alive: true,
        });
        id
    }

    /// Ends the couple (without cancelling its plans, as before Task 8).
    pub fn unlink(&self, couple_id: Uuid) {
        let mut state = self.state();
        if let Some(couple) = state.couples.iter_mut().find(|c| c.id == couple_id) {
            couple.alive = false;
        }
    }

    /// Moves a plan's start time, e.g. into the past.
    pub fn set_start(&self, plan_id: Uuid, starts_at: DateTime<Utc>) {
        self.state().plan_mut(plan_id).starts_at = starts_at;
    }

    /// Every write that reached the fake, in order.
    pub fn writes(&self) -> Vec<Write> {
        self.state().writes.clone()
    }

    pub fn plan(&self, plan_id: Uuid) -> DatePlan {
        self.state()
            .plans
            .iter()
            .find(|p| p.id == plan_id)
            .cloned()
            .expect("plan exists")
    }

    pub fn location(&self, plan_id: Uuid, user_id: Uuid) -> Option<PlanLocation> {
        self.state().locations.get(&(plan_id, user_id)).copied()
    }

    pub fn gift(&self, plan_id: Uuid, user_id: Uuid) -> Option<i64> {
        self.state()
            .gifts
            .get(&(plan_id, user_id))
            .map(|budget| budget.vnd())
    }

    pub fn item_count(&self, plan_id: Uuid) -> usize {
        self.state()
            .items
            .iter()
            .filter(|i| i.plan_id == plan_id)
            .count()
    }
}

impl DatePlanRepository for Arc<FakeDatePlans> {
    async fn create(
        &self,
        plan: &NewDatePlan,
        now: DateTime<Utc>,
    ) -> Result<DatePlan, DatePlanRepoError> {
        let mut state = self.state();
        if plan.mode == Mode::Together && plan.partner_area.is_some() {
            return Err(DatePlanRepoError::WrongMode);
        }
        let couple_id = state.active_couple(plan.creator_id);
        if plan.mode == Mode::Together && couple_id.is_none() {
            return Err(DatePlanRepoError::NotLinked);
        }
        let id = state.new_id();
        let created = DatePlan {
            id,
            creator_id: plan.creator_id,
            couple_id,
            mode: plan.mode,
            starts_at: plan.starts_at.trunc_subsecs(6),
            outing_budget_vnd: plan.outing_budget.vnd(),
            partner_area: plan.partner_area.map(|area| area.name().to_owned()),
            status: PlanStatus::Active,
            cancel_reason: None,
            confirmed_item_id: None,
        };
        state.plans.push(created.clone());
        state.created.insert(id, now);
        if let Some(budget) = plan.gift_budget {
            state.gifts.insert((id, plan.creator_id), budget);
        }
        state.writes.push(Write::Create);
        Ok(created)
    }

    async fn get_for_viewer(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<(DatePlan, Viewer)>, DatePlanRepoError> {
        Ok(self.state().visible(plan_id, user_id))
    }

    async fn list_for_user(
        &self,
        user_id: Uuid,
        scope: ListScope,
        now: DateTime<Utc>,
        page: Page,
    ) -> Result<(Vec<PlanListEntry>, i64), DatePlanRepoError> {
        let state = self.state();
        let mut plans: Vec<DatePlan> = state
            .plans
            .iter()
            .filter(|p| state.visible(p.id, user_id).is_some())
            .filter(|p| (p.phase(now) == Phase::Upcoming) == (scope == ListScope::Upcoming))
            .cloned()
            .collect();
        plans.sort_by_key(|p| (p.starts_at, p.id));
        if scope == ListScope::Past {
            plans.reverse();
        }
        let total = i64::try_from(plans.len()).expect("few plans");
        let entries = plans
            .into_iter()
            .skip(usize::try_from(page.offset()).expect("small offset"))
            .take(usize::try_from(page.limit()).expect("small limit"))
            .map(|plan| PlanListEntry {
                plan,
                confirmed: None,
            })
            .collect();
        Ok((entries, total))
    }

    async fn update(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        changes: &PlanChanges,
        now: DateTime<Utc>,
    ) -> Result<UpdateOutcome, DatePlanRepoError> {
        let mut state = self.state();
        let plan = state.open(plan_id, user_id, now)?;
        if changes.partner_area.is_some() && plan.mode != Mode::Surprise {
            return Err(DatePlanRepoError::WrongMode);
        }
        if !changes.would_change(&plan) {
            return Ok(UpdateOutcome {
                plan,
                changed: false,
            });
        }
        let time_changed = changes
            .starts_at
            .is_some_and(|at| at.trunc_subsecs(6) != plan.starts_at);
        let budget_changed = changes
            .outing_budget
            .is_some_and(|budget| budget.vnd() != plan.outing_budget_vnd);
        {
            let stored = state.plan_mut(plan_id);
            if let Some(at) = changes.starts_at {
                stored.starts_at = at.trunc_subsecs(6);
            }
            if let Some(budget) = changes.outing_budget {
                stored.outing_budget_vnd = budget.vnd();
            }
            if let Some(area) = changes.partner_area {
                stored.partner_area = area.map(|area| area.name().to_owned());
            }
        }
        if plan.mode == Mode::Together {
            if time_changed {
                state.add_system_line(plan_id, user_id, SystemEvent::TimeChanged, now);
            }
            if budget_changed {
                state.add_system_line(plan_id, user_id, SystemEvent::BudgetChanged, now);
            }
        }
        state.writes.push(Write::Update(plan_id));
        let plan = state.plan_mut(plan_id).clone();
        Ok(UpdateOutcome {
            plan,
            changed: true,
        })
    }

    async fn cancel(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<CancelOutcome, DatePlanRepoError> {
        let mut state = self.state();
        let (plan, _) = state
            .visible(plan_id, user_id)
            .ok_or(DatePlanRepoError::NotFound)?;
        if plan.status == PlanStatus::Cancelled {
            return Ok(CancelOutcome::AlreadyCancelled);
        }
        state.open(plan_id, user_id, now)?;
        let stored = state.plan_mut(plan_id);
        stored.status = PlanStatus::Cancelled;
        stored.cancel_reason = Some(CancelReason::ByUser);
        state.locations.retain(|(plan, _), _| *plan != plan_id);
        for pick in state.picks.iter_mut() {
            if pick.plan_id == plan_id && pick.status == PickStatus::Pending {
                pick.status = PickStatus::Cancelled;
                pick.resolved_at = Some(now);
            }
        }
        state.writes.push(Write::Cancel(plan_id));
        Ok(CancelOutcome::Cancelled)
    }

    async fn set_gift_budget(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        budget: Option<Budget>,
        now: DateTime<Utc>,
    ) -> Result<(), DatePlanRepoError> {
        let mut state = self.state();
        state.open(plan_id, user_id, now)?;
        match budget {
            Some(budget) => state.gifts.insert((plan_id, user_id), budget),
            None => state.gifts.remove(&(plan_id, user_id)),
        };
        state.writes.push(Write::SetGiftBudget(plan_id));
        Ok(())
    }

    async fn my_gift_budget(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<Budget>, DatePlanRepoError> {
        Ok(self.state().gifts.get(&(plan_id, user_id)).copied())
    }

    async fn upsert_location(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        location: &PlanLocation,
        now: DateTime<Utc>,
    ) -> Result<(), DatePlanRepoError> {
        let mut state = self.state();
        state.open(plan_id, user_id, now)?;
        state.locations.insert((plan_id, user_id), *location);
        state.writes.push(Write::UpsertLocation(plan_id));
        Ok(())
    }

    async fn location_flags(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
    ) -> Result<LocationFlags, DatePlanRepoError> {
        let state = self.state();
        let mut flags = LocationFlags {
            mine: false,
            partner: false,
        };
        for (plan, user) in state.locations.keys() {
            if *plan == plan_id {
                if *user == user_id {
                    flags.mine = true;
                } else {
                    flags.partner = true;
                }
            }
        }
        Ok(flags)
    }

    async fn locations(&self, plan_id: Uuid) -> Result<Vec<UserLocation>, DatePlanRepoError> {
        Ok(self
            .state()
            .locations
            .iter()
            .filter(|((plan, _), _)| *plan == plan_id)
            .map(|((_, user_id), location)| UserLocation {
                user_id: *user_id,
                location: *location,
            })
            .collect())
    }

    async fn items(&self, plan_id: Uuid) -> Result<Vec<ChatItem>, DatePlanRepoError> {
        Ok(self
            .state()
            .items
            .iter()
            .filter(|i| i.plan_id == plan_id)
            .cloned()
            .collect())
    }

    async fn pending_pick(&self, plan_id: Uuid) -> Result<Option<Pick>, DatePlanRepoError> {
        Ok(self
            .state()
            .picks
            .iter()
            .find(|p| p.plan_id == plan_id && p.status == PickStatus::Pending)
            .cloned())
    }

    async fn add_item(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        content: &ItemContent,
        now: DateTime<Utc>,
    ) -> Result<ChatItem, DatePlanRepoError> {
        if content.kind() == ItemKind::System {
            return Err(DatePlanRepoError::InvalidContent);
        }
        let mut state = self.state();
        state.open_in_mode(plan_id, user_id, Mode::Together, now)?;
        let item = state.push_user_line(plan_id, user_id, content, now)?;
        state.writes.push(Write::AddItem(plan_id));
        Ok(item)
    }

    async fn propose_pick(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        item_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Pick, DatePlanRepoError> {
        let mut state = self.state();
        state.open_in_mode(plan_id, user_id, Mode::Together, now)?;
        if state
            .picks
            .iter()
            .any(|p| p.plan_id == plan_id && p.status == PickStatus::Pending)
        {
            return Err(DatePlanRepoError::PickPending);
        }
        let card = state
            .items
            .iter()
            .any(|i| i.id == item_id && i.plan_id == plan_id && i.content.is_place());
        if !card {
            return Err(DatePlanRepoError::ItemNotPickable);
        }
        let pick = Pick {
            id: state.new_id(),
            plan_id,
            item_id,
            proposer_id: user_id,
            status: PickStatus::Pending,
            created_at: now,
            resolved_at: None,
        };
        state.picks.push(pick.clone());
        state.writes.push(Write::ProposePick(plan_id));
        Ok(pick)
    }

    async fn respond_pick(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        pick_id: Uuid,
        accept: bool,
        now: DateTime<Utc>,
    ) -> Result<Pick, DatePlanRepoError> {
        let mut state = self.state();
        state.open_in_mode(plan_id, user_id, Mode::Together, now)?;
        let index = state
            .pending_index(plan_id, pick_id)
            .ok_or(DatePlanRepoError::PickNotPending)?;
        if state.picks[index].proposer_id == user_id {
            return Err(DatePlanRepoError::NotYourTurn);
        }
        let pick = if accept {
            let pick = state.resolve(index, PickStatus::Accepted, now);
            state.plan_mut(plan_id).confirmed_item_id = Some(pick.item_id);
            state.add_system_line(plan_id, user_id, SystemEvent::Confirmed, now);
            pick
        } else {
            let pick = state.resolve(index, PickStatus::Declined, now);
            state.add_system_line(plan_id, user_id, SystemEvent::PickDeclined, now);
            pick
        };
        state.writes.push(Write::RespondPick(plan_id));
        Ok(pick)
    }

    async fn withdraw_pick(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        pick_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Option<Pick>, DatePlanRepoError> {
        let mut state = self.state();
        state.open_in_mode(plan_id, user_id, Mode::Together, now)?;
        let Some(index) = state.pending_index(plan_id, pick_id) else {
            return Ok(None);
        };
        if state.picks[index].proposer_id != user_id {
            return Err(DatePlanRepoError::NotYourTurn);
        }
        let pick = state.resolve(index, PickStatus::Withdrawn, now);
        state.add_system_line(plan_id, user_id, SystemEvent::PickWithdrawn, now);
        state.writes.push(Write::WithdrawPick(plan_id));
        Ok(Some(pick))
    }

    async fn confirm_surprise(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        place: &ItemContent,
        now: DateTime<Utc>,
    ) -> Result<DatePlan, DatePlanRepoError> {
        if !place.is_place() {
            return Err(DatePlanRepoError::InvalidContent);
        }
        let mut state = self.state();
        state.open_in_mode(plan_id, user_id, Mode::Surprise, now)?;
        let item = state.push_user_line(plan_id, user_id, place, now)?;
        state.plan_mut(plan_id).confirmed_item_id = Some(item.id);
        state.writes.push(Write::ConfirmSurprise(plan_id));
        Ok(state.plan_mut(plan_id).clone())
    }

    async fn delete_stale_locations(&self, _now: DateTime<Utc>) -> Result<u64, DatePlanRepoError> {
        unreachable!("not used by the date plan use cases")
    }

    async fn gift_plans_for_user(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Vec<GiftPlan>, DatePlanRepoError> {
        let state = self.state();
        let mut plans: Vec<GiftPlan> = state
            .plans
            .iter()
            .filter(|p| state.visible(p.id, user_id).is_some())
            .filter(|p| p.phase(now) == Phase::Upcoming)
            .map(|p| state.gift_plan(p, user_id))
            .collect();
        plans.sort_by_key(|p| (p.starts_at, p.plan_id));
        Ok(plans)
    }

    async fn gift_plan_for_user(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<GiftPlan>, DatePlanRepoError> {
        let state = self.state();
        Ok(state
            .visible(plan_id, user_id)
            .map(|(plan, _)| state.gift_plan(&plan, user_id)))
    }
}
