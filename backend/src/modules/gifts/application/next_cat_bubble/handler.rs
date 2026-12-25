use std::collections::HashMap;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::modules::auth::application::services::attempt_limiter::{
    AttemptLimiter, CAT_NEXT_ACTION, CAT_NEXT_PER_USER, LimitKey,
};
use crate::modules::auth::domain::AttemptRepository;
use crate::modules::couples::domain::CoupleRepository;
use crate::modules::date_plans::domain::DatePlanRepository;
use crate::modules::gifts::application::GiftsError;
use crate::modules::gifts::application::next_cat_bubble::{CatBubble, NextCatBubbleCommand};
use crate::modules::gifts::application::occasion_context::{
    OccasionContext, OccasionContextBuilder, Retry, WRITE_ATTEMPTS,
};
use crate::modules::gifts::application::suggest_gift::SuggestGiftHandler;
use crate::modules::gifts::domain::services::cat_timing::{
    appearance_windows, due_appearance, due_reminder, window_moment,
};
use crate::modules::gifts::domain::{
    GiftIdeaRepository, GiftOccasionRepoError, GiftOccasionRepository, OccasionKey, OccasionState,
    Reminder, ReminderStage,
};
use crate::modules::partner_notes::domain::PartnerNoteRepository;
use crate::modules::text_analysis::domain::{KeywordRepository, UnrecognizedRepository};
use crate::modules::users::application::get_current_user::{
    GetCurrentUserHandler, GetCurrentUserQuery,
};
use crate::modules::users::domain::UserRepository;
use crate::modules::wishes::domain::WishRepository;
use crate::shared::actor::Actor;
use crate::shared::time::vn_today;

/// The page asking.
#[derive(Clone, Copy)]
enum Page {
    Home,
    Plan(Uuid),
}

impl Page {
    /// Unknown `context`: `context`: `invalid_choice`. `date_plan` needs a
    /// `plan_id` (`required`) that is a UUID (`invalid`); `home` takes none
    /// (`not_allowed`).
    fn parse(context: &str, plan_id: Option<&str>) -> Result<Self, GiftsError> {
        match (context, plan_id) {
            ("home", None) => Ok(Self::Home),
            ("home", Some(_)) => Err(GiftsError::field("plan_id", "not_allowed")),
            ("date_plan", None) => Err(GiftsError::field("plan_id", "required")),
            ("date_plan", Some(raw)) => Uuid::parse_str(raw)
                .map(Self::Plan)
                .map_err(|_| GiftsError::field("plan_id", "invalid")),
            _ => Err(GiftsError::field("context", "invalid_choice")),
        }
    }
}

/// The suggestion use case, shared with `POST /gifts/suggestion`.
type SharedSuggest<N, C, D, O, I, W, K, U, A> = Arc<SuggestGiftHandler<N, C, D, O, I, W, K, U, A>>;

pub struct NextCatBubbleHandler<N, C, D, O, I, W, K, U, A: AttemptRepository, R> {
    context: OccasionContextBuilder<N, C, D, O>,
    suggest: SharedSuggest<N, C, D, O, I, W, K, U, A>,
    users: Arc<GetCurrentUserHandler<R>>,
    limiter: AttemptLimiter<A>,
}

impl<N, C, D, O, I, W, K, U, A, R> NextCatBubbleHandler<N, C, D, O, I, W, K, U, A, R>
where
    N: PartnerNoteRepository,
    C: CoupleRepository,
    D: DatePlanRepository,
    O: GiftOccasionRepository,
    I: GiftIdeaRepository,
    W: WishRepository,
    K: KeywordRepository,
    U: UnrecognizedRepository,
    A: AttemptRepository,
    R: UserRepository,
{
    pub fn new(
        context: OccasionContextBuilder<N, C, D, O>,
        suggest: SharedSuggest<N, C, D, O, I, W, K, U, A>,
        users: Arc<GetCurrentUserHandler<R>>,
        limiter: AttemptLimiter<A>,
    ) -> Self {
        Self {
            context,
            suggest,
            users,
            limiter,
        }
    }

    /// In order: `Validation` for a body that cannot be read (nothing
    /// counted, nothing read); `RateLimited` past 60 calls in 10 minutes
    /// (the call is counted before anything else, P60); on a plan's page,
    /// `NotFound` for a plan the caller may not see (the partner's surprise
    /// plan answers like an unknown id). Then the bubble, or `None`: also
    /// for a plan that has started or was cancelled, which has nothing more
    /// to say (not an error: the page may have been open since).
    ///
    /// When the caller's couple changed in between (an unlink or a link at
    /// that moment), the whole decision is made again once from fresh
    /// data, then 500. A gift bubble whose suggestion step meets that
    /// change has already used its appearance, so the second decision
    /// shows another bubble or none. Likewise, when the suggestion step
    /// fails in any other way after the appearance was recorded (500), that
    /// window is spent: the cat does not come back in it.
    pub async fn execute(
        &self,
        command: NextCatBubbleCommand,
    ) -> Result<Option<CatBubble>, GiftsError> {
        let page = Page::parse(&command.context, command.plan_id.as_deref())?;
        let actor = command.actor;
        self.limiter
            .acquire(&[&[LimitKey::user(
                CAT_NEXT_ACTION,
                actor.user_id,
                CAT_NEXT_PER_USER,
            )]])
            .await?;
        let mut attempt = 0;
        loop {
            attempt += 1;
            let now = self.context.now();
            let result = match page {
                Page::Home => self.home(actor, now).await,
                Page::Plan(plan_id) => self.plan_page(actor, plan_id, now).await,
            };
            match result {
                Err(Retry::CoupleChanged) if attempt < WRITE_ATTEMPTS => {}
                Err(Retry::CoupleChanged) => {
                    return Err(GiftOccasionRepoError::CoupleChanged.into());
                }
                Err(Retry::Failed(error)) => return Err(error),
                Ok(bubble) => return Ok(bubble),
            }
        }
    }

    /// The home page: late reminders, then early ones (each nearest first,
    /// then by key), then the plans whose random suggestion is due, by the
    /// moment of the due window (earliest first), then start time, then id.
    async fn home(&self, actor: Actor, now: DateTime<Utc>) -> Result<Option<CatBubble>, Retry> {
        let user_id = actor.user_id;
        let gender = self
            .users
            .execute(GetCurrentUserQuery { actor_id: user_id })
            .await
            .map_err(GiftsError::from)?
            .gender;
        let calendar = self.context.reminder_calendar(actor, now, gender).await?;
        let occasions = self.context.occasions();
        let keys: Vec<OccasionKey> = calendar
            .occasions
            .iter()
            .map(|occasion| occasion.key)
            .chain(
                calendar
                    .plans
                    .iter()
                    .map(|plan| OccasionKey::plan(plan.plan_id)),
            )
            .collect();
        let states: HashMap<OccasionKey, OccasionState> = occasions
            .state(user_id, &keys)
            .await
            .map_err(GiftsError::from)?
            .into_iter()
            .map(|state| (state.key, state))
            .collect();
        let state_of = |key: OccasionKey| {
            states
                .get(&key)
                .cloned()
                .unwrap_or_else(|| OccasionState::new(key))
        };

        // `calendar.occasions` is sorted by date then key, and the sort is
        // stable: late reminders first, each group nearest first.
        let mut reminders: Vec<(OccasionKey, ReminderStage, bool, bool, u32)> = calendar
            .occasions
            .iter()
            .filter_map(|occasion| {
                let prepared_by_plan = calendar.plan_on(occasion).is_some();
                let state = state_of(occasion.key).reminder_state(prepared_by_plan);
                let (stage, prepared, days_left) =
                    match due_reminder(occasion.date, calendar.today, &state)? {
                        Reminder::Early { days_left } => (ReminderStage::Early, false, days_left),
                        Reminder::LatePrepared { days_left } => {
                            (ReminderStage::Late, true, days_left)
                        }
                        Reminder::LateUnprepared { days_left } => {
                            (ReminderStage::Late, false, days_left)
                        }
                    };
                // An early reminder only shows unprepared, so never with a plan.
                let has_plan = prepared_by_plan && stage == ReminderStage::Late;
                Some((occasion.key, stage, prepared, has_plan, days_left))
            })
            .collect();
        reminders.sort_by_key(|(_, stage, _, _, _)| *stage == ReminderStage::Early);
        for (key, stage, prepared, has_plan, days_left) in reminders {
            if occasions
                .mark_reminder(user_id, calendar.couple_id, &key, stage, now)
                .await?
            {
                return Ok(Some(CatBubble::Reminder {
                    stage,
                    prepared,
                    has_plan,
                    days_left,
                    occasion: key,
                }));
            }
        }

        let mut due: Vec<(DateTime<Utc>, DateTime<Utc>, Uuid)> = calendar
            .plans
            .iter()
            .filter_map(|plan| {
                let state = state_of(OccasionKey::plan(plan.plan_id)).appearance_state();
                let index = due_appearance(
                    plan.plan_id,
                    user_id,
                    plan.created_at,
                    plan.starts_at,
                    now,
                    &state,
                )?;
                let windows = appearance_windows(plan.created_at, plan.starts_at);
                let window = windows.get(usize::from(index))?;
                let moment = window_moment(window, plan.plan_id, user_id, index);
                Some((moment, plan.starts_at, plan.plan_id))
            })
            .collect();
        due.sort_unstable();
        for (_, _, plan_id) in due {
            let context = match self
                .context
                .build(actor, OccasionKey::plan(plan_id), now)
                .await
            {
                Ok(context) => context,
                // Cancelled or unlinked away in between: the next plan.
                Err(GiftsError::NotFound | GiftsError::PlanClosed) => continue,
                Err(error) => return Err(error.into()),
            };
            if let Some(bubble) = self.plan_bubble(actor, &context, now).await? {
                return Ok(Some(bubble));
            }
        }
        Ok(None)
    }

    /// A plan's page: only that plan (P57).
    async fn plan_page(
        &self,
        actor: Actor,
        plan_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Option<CatBubble>, Retry> {
        let context = match self
            .context
            .build(actor, OccasionKey::plan(plan_id), now)
            .await
        {
            Ok(context) => context,
            Err(GiftsError::PlanClosed) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        self.plan_bubble(actor, &context, now).await
    }

    /// The random suggestion of a plan context, if its window is due and
    /// still free (P51). With the caller's gift budget, the first gift of
    /// a new round, as `POST /gifts/suggestion` with `restart` would pick
    /// it, but without spending a `gift_suggest` attempt; without one, the
    /// cat asks for the budget first (P53), which still counts as the
    /// window's appearance. The appearance is recorded before the gift is
    /// picked: if picking then fails, the window is spent.
    ///
    /// One evening is one occasion (P49): an ending answer (chosen, own
    /// gift, no gift; not "ready", which only answers a reminder) stored
    /// under any calendar key on the plan's day also ends the plan's
    /// suggestions, and nothing is recorded. Known limit, the other way
    /// round: a gift chosen under the plan's key does not prepare the
    /// calendar occasion once the plan is cancelled, so its late reminder
    /// then says "not prepared". Likewise a budget set under the calendar
    /// key before the plan existed is not the plan's budget (P49 uses the
    /// plan's), so the plan's first bubble still asks for one.
    async fn plan_bubble(
        &self,
        actor: Actor,
        context: &OccasionContext,
        now: DateTime<Utc>,
    ) -> Result<Option<CatBubble>, Retry> {
        let Some(plan) = &context.plan else {
            return Ok(None);
        };
        let user_id = actor.user_id;
        let occasions = self.context.occasions();
        let Some(window) = due_appearance(
            plan.plan_id,
            user_id,
            plan.created_at,
            plan.starts_at,
            now,
            &context.state.appearance_state(),
        ) else {
            return Ok(None);
        };
        // Read only when a window is due: most calls stop above.
        if !context.same_evening.is_empty()
            && occasions
                .state(user_id, &context.same_evening)
                .await
                .map_err(GiftsError::from)?
                .iter()
                .any(|state| state.appearance_state().resolved)
        {
            return Ok(None);
        }
        if !occasions
            .record_appearance(
                user_id,
                context.couple_id,
                &context.key,
                window,
                vn_today(now),
            )
            .await?
        {
            return Ok(None);
        }
        let suggestion = match context.budget_vnd {
            Some(_) => self.suggest.suggest(actor, context, true).await?,
            None => None,
        };
        Ok(Some(CatBubble::Gift {
            occasion: context.key,
            budget_required: context.budget_vnd.is_none(),
            suggestion,
        }))
    }
}
