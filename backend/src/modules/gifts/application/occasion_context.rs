//! What every gift use case knows about one occasion of the signed-in user
//! (plan 4 Task 6, P49, P52): the occasion key after the plan rule, the
//! plan behind it, the user's own budget, the user's current couple, the
//! occasion tag for "fits the occasion" (spec §7.4) and the user's stored
//! state. Built only from the user's own data, read through the other
//! modules' use cases (P60), so a key the user does not have answers
//! `NotFound`:
//! - `plan-{id}`: a plan the user may see (`GetGiftPlanHandler`; the
//!   partner's surprise plan answers like an unknown id), still upcoming
//!   (`PlanClosed` otherwise). Its tag is that of a calendar occasion on its
//!   day (Vietnam time), if any.
//! - a holiday, birthday or anniversary key: one of the user's own next
//!   occasions within 365 days (`calendar::upcoming`, every holiday, O12(a);
//!   the birthday from the user's own notes; the anniversary of the current
//!   couple). When an upcoming plan the user sees falls on its day, the
//!   occasion becomes that plan's (P49): the earliest start, then the
//!   lowest id (`ListGiftPlansHandler` returns them in that order).
//! - `casual-{d}`: only when `d` is today in Vietnam.
//!
//! Never log a context: its key holds a date or a plan id, and its budget
//! is private (P63). Its `Debug` prints neither.

use std::fmt;
use std::sync::Arc;

use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

use crate::modules::couples::application::get_my_couple::{
    GetMyCoupleHandler, GetMyCoupleQuery, MyCouple,
};
use crate::modules::couples::domain::CoupleRepository;
use crate::modules::date_plans::application::get_gift_plan::GetGiftPlanHandler;
use crate::modules::date_plans::application::list_gift_plans::ListGiftPlansHandler;
use crate::modules::date_plans::domain::{DatePlanRepository, GiftPlan, Phase};
use crate::modules::gifts::application::GiftsError;
use crate::modules::gifts::domain::services::calendar;
use crate::modules::gifts::domain::{
    CalendarInput, CalendarOccasion, GiftOccasionRepoError, GiftOccasionRepository, OccasionKey,
    OccasionKind, OccasionState, OccasionTag,
};
use crate::modules::partner_notes::application::get_partner_facts::GetPartnerFactsHandler;
use crate::modules::partner_notes::domain::PartnerNoteRepository;
use crate::modules::users::domain::Gender;
use crate::shared::actor::Actor;
use crate::shared::clock::Clock;
use crate::shared::time::vn_today;

/// How far ahead calendar occasions are listed and accepted (P52).
pub const CALENDAR_DAYS: u32 = 365;

/// How far ahead the reminder calendar looks: reminders start at T-7 (P50).
pub const REMINDER_DAYS: u32 = 7;

/// How many times a write is tried when the user's couple changed in
/// between (an unlink or a link at that very moment): built again once.
pub(crate) const WRITE_ATTEMPTS: usize = 2;

/// Why one attempt of a write path stopped: the couple changed in between
/// (build the request again, at most `WRITE_ATTEMPTS` times in all), or
/// any other error.
pub(crate) enum Retry {
    CoupleChanged,
    Failed(GiftsError),
}

impl From<GiftsError> for Retry {
    fn from(error: GiftsError) -> Self {
        Self::Failed(error)
    }
}

impl From<GiftOccasionRepoError> for Retry {
    fn from(error: GiftOccasionRepoError) -> Self {
        match error {
            GiftOccasionRepoError::CoupleChanged => Self::CoupleChanged,
            other => Self::Failed(other.into()),
        }
    }
}

/// Reads a key from a request body (P59: keys travel in bodies only).
/// Anything that is not a canonical key is `occasion`: `invalid`.
pub fn parse_occasion(raw: &str) -> Result<OccasionKey, GiftsError> {
    OccasionKey::parse(raw).map_err(|_| GiftsError::field("occasion", "invalid"))
}

/// One occasion of the signed-in user, ready for a gift use case.
#[derive(Clone)]
pub struct OccasionContext {
    /// The key the user's state is stored under: the plan's key when a
    /// calendar occasion fell on a plan's day (P49).
    pub key: OccasionKey,
    /// The plan of a plan occasion (also after the P49 switch).
    pub plan: Option<GiftPlan>,
    /// The user's own gift budget: the plan's (`date_plan_gift_budgets`)
    /// or the occasion's (`gift_occasions`).
    pub budget_vnd: Option<i64>,
    /// The user's current couple, `None` while single: every write checks
    /// it is still the current one.
    pub couple_id: Option<Uuid>,
    /// For "fits the occasion"; `None` for a casual date or a plan on no
    /// calendar occasion's day.
    pub occasion_tag: Option<OccasionTag>,
    /// The other keys of the same occasion (P49: one evening is one
    /// occasion): for a plan, every calendar occasion on its day. A gift chosen
    /// under any of them is "this occasion" for the history, not "another
    /// occasion".
    pub same_evening: Vec<OccasionKey>,
    /// The user's stored state of `key`, or a fresh one.
    pub state: OccasionState,
}

impl OccasionContext {
    /// Every key of this occasion: `key` and `same_evening`.
    pub fn all_keys(&self) -> Vec<OccasionKey> {
        std::iter::once(self.key)
            .chain(self.same_evening.iter().copied())
            .collect()
    }
}

/// Written by hand: the key holds a date or a plan id and the budget is
/// private (P63).
impl fmt::Debug for OccasionContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OccasionContext")
            .field("key", &self.key)
            .field("has_plan", &self.plan.is_some())
            .field("has_budget", &self.budget_vnd.is_some())
            .field("linked", &self.couple_id.is_some())
            .field("occasion_tag", &self.occasion_tag)
            .finish_non_exhaustive()
    }
}

/// The user's calendar at one instant: the couple, every upcoming calendar
/// occasion and every upcoming plan the user sees.
pub(crate) struct Calendar {
    pub couple_id: Option<Uuid>,
    pub today: NaiveDate,
    /// Sorted by date, then key.
    pub occasions: Vec<CalendarOccasion>,
    /// Soonest first, then by id.
    pub plans: Vec<GiftPlan>,
    input: CalendarInput,
}

impl Calendar {
    /// The first plan on `occasion`'s day (P49): earliest start, then id.
    pub fn plan_on(&self, occasion: &CalendarOccasion) -> Option<&GiftPlan> {
        self.plans
            .iter()
            .find(|plan| calendar::matches_plan_date(occasion, vn_today(plan.starts_at)))
    }

    /// Every calendar occasion a plan on `date` belongs to (Christmas also
    /// on 25/12; a birthday on Valentine's day gives two).
    fn occasions_on(&self, date: NaiveDate) -> Vec<CalendarOccasion> {
        let Some(today) = date.pred_opt() else {
            return Vec::new();
        };
        let input = CalendarInput {
            today,
            ..self.input
        };
        calendar::upcoming(&input, 1, false)
            .into_iter()
            .filter(|occasion| calendar::matches_plan_date(occasion, date))
            .collect()
    }
}

/// Which calendar a `Calendar` is.
#[derive(Clone, Copy)]
enum Rules {
    /// What the user may ask about: every holiday of the next 365 days.
    Manual,
    /// What the cat reminds of: the caller's gender and O11.
    Reminders(Option<Gender>),
}

/// The occasion whose tag a plan on `date` takes: one on that very day
/// first, else Christmas (24/12) for a plan on 25/12.
fn tag_occasion(occasions: &[CalendarOccasion], date: NaiveDate) -> Option<&CalendarOccasion> {
    occasions
        .iter()
        .min_by_key(|occasion| occasion.date != date)
}

/// Builds `OccasionContext`s. Shared by the gift use cases; cheap to clone.
pub struct OccasionContextBuilder<N, C, D, O> {
    facts: Arc<GetPartnerFactsHandler<N>>,
    couple: Arc<GetMyCoupleHandler<C>>,
    list_plans: Arc<ListGiftPlansHandler<D>>,
    get_plan: Arc<GetGiftPlanHandler<D>>,
    occasions: O,
    clock: Arc<dyn Clock>,
}

impl<N, C, D, O: Clone> Clone for OccasionContextBuilder<N, C, D, O> {
    fn clone(&self) -> Self {
        Self {
            facts: self.facts.clone(),
            couple: self.couple.clone(),
            list_plans: self.list_plans.clone(),
            get_plan: self.get_plan.clone(),
            occasions: self.occasions.clone(),
            clock: self.clock.clone(),
        }
    }
}

impl<N, C, D, O> OccasionContextBuilder<N, C, D, O>
where
    N: PartnerNoteRepository,
    C: CoupleRepository,
    D: DatePlanRepository,
    O: GiftOccasionRepository,
{
    pub fn new(
        facts: Arc<GetPartnerFactsHandler<N>>,
        couple: Arc<GetMyCoupleHandler<C>>,
        list_plans: Arc<ListGiftPlansHandler<D>>,
        get_plan: Arc<GetGiftPlanHandler<D>>,
        occasions: O,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            facts,
            couple,
            list_plans,
            get_plan,
            occasions,
            clock,
        }
    }

    pub fn occasions(&self) -> &O {
        &self.occasions
    }

    pub fn now(&self) -> DateTime<Utc> {
        self.clock.now()
    }

    /// The user's current couple and anniversary.
    async fn couple(&self, actor: Actor) -> Result<(Option<Uuid>, Option<NaiveDate>), GiftsError> {
        Ok(
            match self.couple.execute(GetMyCoupleQuery { actor }).await? {
                MyCouple::Linked(view) => (Some(view.couple_id), view.anniversary_on),
                MyCouple::Single { .. } => (None, None),
            },
        )
    }

    /// The user's calendar at `now`: always the user's own notes, couple
    /// and visible plans (`actor` comes from the token). Manual asks list
    /// every holiday of the next 365 days (O12(a)), so neither the gender
    /// rule nor O11 applies.
    pub(crate) async fn calendar(
        &self,
        actor: Actor,
        now: DateTime<Utc>,
    ) -> Result<Calendar, GiftsError> {
        self.calendar_for(actor, now, Rules::Manual).await
    }

    /// The reminder calendar at `now` (P50): occasions of the next
    /// `REMINDER_DAYS` days, holidays only by the gender rule of `gender`
    /// (the caller's own, P60) and only for a linked user or one who wrote
    /// notes or a birthday about the partner (O11(b)). Birthday and
    /// anniversary as in [`calendar`](Self::calendar).
    pub(crate) async fn reminder_calendar(
        &self,
        actor: Actor,
        now: DateTime<Utc>,
        gender: Option<Gender>,
    ) -> Result<Calendar, GiftsError> {
        self.calendar_for(actor, now, Rules::Reminders(gender))
            .await
    }

    async fn calendar_for(
        &self,
        actor: Actor,
        now: DateTime<Utc>,
        rules: Rules,
    ) -> Result<Calendar, GiftsError> {
        let user_id = actor.user_id;
        let (couple_id, anniversary_on) = self.couple(actor).await?;
        let facts = self.facts.execute(user_id).await?;
        let today = vn_today(now);
        let (gender, holidays_eligible, days, for_reminders) = match rules {
            Rules::Manual => (None, true, CALENDAR_DAYS, false),
            Rules::Reminders(gender) => (
                gender,
                calendar::eligible_for_holidays(
                    couple_id.is_some(),
                    facts.has_notes || facts.birthday.is_some(),
                ),
                REMINDER_DAYS,
                true,
            ),
        };
        let input = CalendarInput {
            today,
            gender,
            holidays_eligible,
            partner_birthday: facts.birthday,
            anniversary_on,
        };
        let occasions = calendar::upcoming(&input, days, for_reminders);
        let plans = self.list_plans.execute(user_id, now).await?;
        Ok(Calendar {
            couple_id,
            today,
            occasions,
            plans,
            input,
        })
    }

    /// The context of `key` for `actor` at `now`, a calendar occasion on a
    /// plan's day switched to that plan (P49).
    pub async fn build(
        &self,
        actor: Actor,
        key: OccasionKey,
        now: DateTime<Utc>,
    ) -> Result<OccasionContext, GiftsError> {
        self.build_with(actor, key, now, true).await
    }

    /// Like [`build`](Self::build) but a calendar key stays itself even on
    /// a plan's day: for "Không" and "Sẵn sàng rồi", which answer the
    /// calendar occasion's reminder (P50).
    pub async fn build_calendar(
        &self,
        actor: Actor,
        key: OccasionKey,
        now: DateTime<Utc>,
    ) -> Result<OccasionContext, GiftsError> {
        self.build_with(actor, key, now, false).await
    }

    async fn build_with(
        &self,
        actor: Actor,
        key: OccasionKey,
        now: DateTime<Utc>,
        follow_plans: bool,
    ) -> Result<OccasionContext, GiftsError> {
        let user_id = actor.user_id;
        let calendar = self.calendar(actor, now).await?;
        let (key, plan, occasion_tag, same_evening) = match key.kind() {
            OccasionKind::Plan(plan_id) => {
                let (plan, phase) = self
                    .get_plan
                    .execute(plan_id, user_id, now)
                    .await?
                    .ok_or(GiftsError::NotFound)?;
                if phase != Phase::Upcoming {
                    return Err(GiftsError::PlanClosed);
                }
                let date = vn_today(plan.starts_at);
                let on_day = calendar.occasions_on(date);
                let tag = tag_occasion(&on_day, date).and_then(|occasion| occasion.kind.tag());
                let same_evening = on_day.iter().map(|occasion| occasion.key).collect();
                (key, Some(plan), tag, same_evening)
            }
            OccasionKind::Casual => {
                if key.date() != Some(calendar.today) {
                    return Err(GiftsError::NotFound);
                }
                (key, None, None, Vec::new())
            }
            OccasionKind::Holiday(_) | OccasionKind::Birthday | OccasionKind::Anniversary => {
                let occasion = calendar
                    .occasions
                    .iter()
                    .find(|occasion| occasion.key == key)
                    .ok_or(GiftsError::NotFound)?;
                let tag = occasion.kind.tag();
                match calendar.plan_on(occasion).filter(|_| follow_plans) {
                    // Every calendar key of the plan's evening, `key` among
                    // them (a birthday on Valentine's day gives two).
                    Some(plan) => (
                        OccasionKey::plan(plan.plan_id),
                        Some(plan.clone()),
                        tag,
                        calendar
                            .occasions_on(vn_today(plan.starts_at))
                            .iter()
                            .map(|occasion| occasion.key)
                            .collect(),
                    ),
                    None => (key, None, tag, Vec::new()),
                }
            }
        };
        let state = self
            .occasions
            .state(user_id, &[key])
            .await?
            .into_iter()
            .next()
            .unwrap_or_else(|| OccasionState::new(key));
        let budget_vnd = match &plan {
            Some(plan) => plan.my_gift_budget_vnd,
            None => state.budget_vnd,
        };
        Ok(OccasionContext {
            key,
            plan,
            budget_vnd,
            couple_id: calendar.couple_id,
            occasion_tag,
            same_evening,
            state,
        })
    }
}
