//! Unit tests of the gift suggestion use cases (plan 4 Task 6) on
//! hand-written fakes: who is read (the actor as giver, the actor's own
//! notes), the occasion rules of `occasion_context` (P49, P52), the budget
//! gate, the couple re-check, and that no gift action reaches the date
//! plan module beyond the silent gift budget.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::modules::auth::application::services::AttemptLimiter;
use crate::modules::couples::application::get_my_couple::GetMyCoupleHandler;
use crate::modules::couples::application::test_support::{
    AN, BO, COUPLE, Call, FakeCouples, an_with_bo,
};
use crate::modules::date_plans::application::get_gift_plan::GetGiftPlanHandler;
use crate::modules::date_plans::application::list_gift_plans::ListGiftPlansHandler;
use crate::modules::date_plans::application::set_gift_budget::SetGiftBudgetHandler;
use crate::modules::date_plans::application::test_support::{
    FakeAttempts, FakeClock, FakeDatePlans, Write,
};
use crate::modules::date_plans::domain::{Budget, DatePlanRepository, Mode, NewDatePlan};
use crate::modules::gifts::application::GiftsError;
use crate::modules::gifts::application::answer_gift::{AnswerGiftCommand, AnswerGiftHandler};
use crate::modules::gifts::application::list_occasions::{
    ListOccasionsHandler, ListOccasionsQuery,
};
use crate::modules::gifts::application::occasion_context::{
    OccasionContext, OccasionContextBuilder,
};
use crate::modules::gifts::application::set_occasion_budget::{
    SetOccasionBudgetCommand, SetOccasionBudgetHandler,
};
use crate::modules::gifts::application::suggest_gift::{
    GiftSuggestion, SuggestGiftCommand, SuggestGiftHandler,
};
use crate::modules::gifts::application::test_support::{FakeGiftIdeas, FakeGiftOccasions};
use crate::modules::gifts::domain::{
    GiftIdea, GiftIdeaFields, GiftIdeaInput, GiftWeights, Holiday, OccasionKey, OccasionTag,
    ReasonKind,
};
use crate::modules::partner_notes::application::get_partner_facts::GetPartnerFactsHandler;
use crate::modules::partner_notes::application::get_partner_tags::GetPartnerTagsHandler;
use crate::modules::partner_notes::application::test_support::{FakeNotes, analysis};
use crate::modules::partner_notes::domain::{PartnerBirthday, PartnerNoteRepository};
use crate::modules::text_analysis::application::test_support::{FakeKeywords, FakeUnrecognized};
use crate::modules::text_analysis::domain::{KeywordKind, NewKeyword};
use crate::modules::wishes::application::get_wishes_for_giver::GetWishesForGiverHandler;
use crate::modules::wishes::application::test_support::FakeWishes;
use crate::shared::actor::{Actor, Role};

type Context = OccasionContextBuilder<
    Arc<FakeNotes>,
    Arc<FakeCouples>,
    Arc<FakeDatePlans>,
    Arc<FakeGiftOccasions>,
>;

type FakeSuggest = SuggestGiftHandler<
    Arc<FakeNotes>,
    Arc<FakeCouples>,
    Arc<FakeDatePlans>,
    Arc<FakeGiftOccasions>,
    Arc<FakeGiftIdeas>,
    Arc<FakeWishes>,
    Arc<FakeKeywords>,
    Arc<FakeUnrecognized>,
    Arc<FakeAttempts>,
>;

/// 2026-12-10T12:00:00Z: Vietnam day 2026-12-10.
fn now() -> DateTime<Utc> {
    "2026-12-10T12:00:00Z".parse().expect("valid timestamp")
}

const TODAY: &str = "casual-2026-12-10";
const VALENTINE: &str = "valentine-2027-02-14";

fn at(rfc3339: &str) -> DateTime<Utc> {
    rfc3339.parse().expect("valid timestamp")
}

fn actor(user_id: Uuid) -> Actor {
    Actor {
        user_id,
        role: Role::User,
    }
}

fn key(raw: &str) -> OccasionKey {
    OccasionKey::parse(raw).expect("valid key")
}

fn keyword(kind: KeywordKind, phrase: &str, name: Option<&str>, tags: &[&str]) -> NewKeyword {
    let tags: Vec<String> = tags.iter().map(|t| (*t).to_owned()).collect();
    NewKeyword::validate(kind, phrase, name, &tags, None).expect("valid keyword")
}

fn dictionary() -> Arc<FakeKeywords> {
    FakeKeywords::with_entries(vec![
        keyword(
            KeywordKind::Gift,
            "nến thơm",
            Some("Nến thơm"),
            &["thư giãn"],
        ),
        keyword(KeywordKind::Gift, "son", Some("Son"), &["làm đẹp"]),
        keyword(KeywordKind::Context, "thư giãn", None, &["thư giãn"]),
        keyword(KeywordKind::Context, "làm đẹp", None, &["làm đẹp"]),
        keyword(KeywordKind::Intensity, "rất muốn", None, &[]),
        keyword(KeywordKind::Stopword, "muốn", None, &[]),
        keyword(KeywordKind::Stopword, "thích", None, &[]),
    ])
}

/// Every fake, shared by the handlers a test builds.
struct World {
    notes: Arc<FakeNotes>,
    couples: Arc<FakeCouples>,
    plans: Arc<FakeDatePlans>,
    occasions: Arc<FakeGiftOccasions>,
    ideas: Arc<FakeGiftIdeas>,
    wishes: Arc<FakeWishes>,
    attempts: Arc<FakeAttempts>,
    keywords: Arc<FakeKeywords>,
    phrases: Arc<FakeUnrecognized>,
    clock: Arc<FakeClock>,
}

impl World {
    /// An, linked with Bo (`FakeCouples` answers for An's point of view).
    fn linked() -> Self {
        Self::with_couples(FakeCouples::linked(an_with_bo()))
    }

    fn single() -> Self {
        Self::with_couples(FakeCouples::new())
    }

    fn with_couples(couples: Arc<FakeCouples>) -> Self {
        Self {
            notes: FakeNotes::new(),
            couples,
            plans: FakeDatePlans::new(),
            occasions: FakeGiftOccasions::new(),
            ideas: FakeGiftIdeas::new(),
            wishes: FakeWishes::new(),
            attempts: FakeAttempts::new(),
            keywords: dictionary(),
            phrases: FakeUnrecognized::new(),
            clock: FakeClock::at(now()),
        }
    }

    fn context(&self) -> Context {
        OccasionContextBuilder::new(
            Arc::new(GetPartnerFactsHandler::new(self.notes.clone())),
            Arc::new(GetMyCoupleHandler::new(
                self.couples.clone(),
                self.clock.clone(),
            )),
            Arc::new(ListGiftPlansHandler::new(self.plans.clone())),
            Arc::new(GetGiftPlanHandler::new(self.plans.clone())),
            self.occasions.clone(),
            self.clock.clone(),
        )
    }

    fn suggest(&self) -> FakeSuggest {
        let text = || analysis(self.keywords.clone(), self.phrases.clone());
        SuggestGiftHandler::new(
            self.context(),
            self.ideas.clone(),
            Arc::new(GetWishesForGiverHandler::new(
                self.wishes.clone(),
                text(),
                self.couples.clone(),
            )),
            Arc::new(GetPartnerTagsHandler::new(self.notes.clone(), text())),
            AttemptLimiter::new(self.attempts.clone(), self.clock.clone()),
            GiftWeights::default(),
        )
    }

    fn budget(
        &self,
    ) -> SetOccasionBudgetHandler<
        Arc<FakeNotes>,
        Arc<FakeCouples>,
        Arc<FakeDatePlans>,
        Arc<FakeGiftOccasions>,
    > {
        SetOccasionBudgetHandler::new(
            self.context(),
            Arc::new(SetGiftBudgetHandler::new(
                self.plans.clone(),
                self.clock.clone(),
            )),
        )
    }

    fn answer(
        &self,
    ) -> AnswerGiftHandler<
        Arc<FakeNotes>,
        Arc<FakeCouples>,
        Arc<FakeDatePlans>,
        Arc<FakeGiftOccasions>,
    > {
        AnswerGiftHandler::new(self.context())
    }

    async fn set_budget(&self, occasion: &str, amount: i64) -> Result<Option<i64>, GiftsError> {
        self.budget()
            .execute(SetOccasionBudgetCommand {
                actor: actor(AN),
                occasion: occasion.to_owned(),
                amount_vnd: Some(amount),
            })
            .await
    }

    async fn suggestion(
        &self,
        occasion: &str,
        restart: bool,
    ) -> Result<Option<GiftSuggestion>, GiftsError> {
        self.suggest()
            .execute(SuggestGiftCommand {
                actor: actor(AN),
                occasion: occasion.to_owned(),
                restart,
            })
            .await
    }

    /// A plan of `creator` starting at `starts_at`, created now.
    async fn plan(&self, creator: Uuid, mode: Mode, starts_at: &str, gift: Option<i64>) -> Uuid {
        self.plans
            .create(
                &NewDatePlan {
                    creator_id: creator,
                    mode,
                    starts_at: at(starts_at),
                    outing_budget: Budget::outing(500_000).expect("budget"),
                    partner_area: None,
                    gift_budget: gift.map(|vnd| Budget::gift(vnd).expect("budget")),
                },
                now(),
            )
            .await
            .expect("create plan")
            .id
    }
}

fn idea(name: &str, price: (i64, i64)) -> GiftIdea {
    let fields = GiftIdeaFields::validate(&GiftIdeaInput {
        name: name.to_owned(),
        gift_type: None,
        price_min_vnd: price.0,
        price_max_vnd: price.1,
        tags: Vec::new(),
        occasions: Vec::new(),
    })
    .expect("valid idea");
    GiftIdea {
        id: Uuid::from_u128(0x1DEA),
        fields,
        hidden: false,
    }
}

#[tokio::test]
async fn suggestion_reads_wishes_for_the_actor_as_giver_and_tags_from_actors_notes() {
    let world = World::linked();
    world.wishes.seed(BO, "rất muốn nến thơm 300k");
    // An's own wish is never a gift for Bo's giver.
    world.wishes.seed(AN, "rất muốn son 200k");
    world.notes.seed(AN, "thích thư giãn");
    world.notes.seed(BO, "thích làm đẹp");
    world.set_budget(TODAY, 500_000).await.expect("budget");

    let suggestion = world
        .suggestion(TODAY, true)
        .await
        .expect("suggest")
        .expect("a gift");
    assert_eq!(suggestion.gift_name, "Nến thơm");
    assert_eq!(
        (suggestion.price_min_vnd, suggestion.price_max_vnd),
        (300_000, 300_000)
    );
    assert_eq!(suggestion.reason.kind, ReasonKind::VeryWanted);

    // Wishes of the partner found through the actor as giver; tags of the
    // actor's own notes only.
    assert_eq!(world.wishes.calls(), [("list", BO)]);
    assert!(
        world
            .couples
            .calls()
            .iter()
            .all(|call| matches!(call, Call::ActiveCouple(AN) | Call::PartnerOf(AN))),
        "{:?}",
        world.couples.calls()
    );
    assert!(world.couples.calls().contains(&Call::PartnerOf(AN)));
    let note_reads: Vec<Uuid> = world.notes.calls().into_iter().map(|(_, id)| id).collect();
    assert!(note_reads.iter().all(|id| *id == AN), "{note_reads:?}");
    // The gift being shown is stored for An, checked against An's couple.
    let writes = world.occasions.writes();
    let show = writes.last().expect("a write");
    assert_eq!(
        (show.method, show.user_id, show.couple_id, show.key),
        ("show", AN, Some(COUPLE), key(TODAY))
    );
    assert_eq!(world.attempts.recorded(), 1);
    // The only wish is shown: no next gift.
    assert!(
        world
            .suggestion(TODAY, false)
            .await
            .expect("suggest")
            .is_none()
    );
}

#[tokio::test]
async fn suggest_without_budget_is_budget_required() {
    let world = World::single();
    world.ideas.insert(idea("Món A", (100_000, 200_000)));
    let plan = world
        .plan(AN, Mode::Surprise, "2027-01-20T11:00:00Z", None)
        .await;

    for occasion in [
        TODAY.to_owned(),
        format!("plan-{plan}"),
        VALENTINE.to_owned(),
    ] {
        let err = world
            .suggestion(&occasion, true)
            .await
            .expect_err("no budget");
        assert!(matches!(err, GiftsError::BudgetRequired), "{err:?}");
    }
    // Refused before the attempt is counted or anything is read or written.
    assert_eq!(world.attempts.recorded(), 0);
    assert!(world.occasions.writes().is_empty());
    assert!(world.ideas.calls().is_empty());
    assert!(world.wishes.calls().is_empty());
}

/// No gift use case holds a `PlanEvents` (the WebSocket notices of P42), so
/// none can notify; the only date plan write a gift action makes is the
/// caller's own gift budget, through `SetGiftBudgetHandler`, which tells
/// nobody. The integration test `partners_view_is_unchanged_after_a_
/// suggestion_is_chosen` checks a real socket stays silent.
#[tokio::test]
async fn gift_actions_never_notify_plan_events() {
    let world = World::linked();
    // No gift handler holds a `PlanEvents`: that no gift action can notify
    // the plan's WebSocket is guaranteed by the types. What is checked here
    // is that the only date plan write is the silent gift budget.
    world.plans.link(AN, BO);
    world.ideas.insert(idea("Món A", (100_000, 200_000)));
    let together = world
        .plan(AN, Mode::Together, "2027-01-20T11:00:00Z", None)
        .await;
    let plan_key = format!("plan-{together}");

    ListOccasionsHandler::new(world.context())
        .execute(ListOccasionsQuery { actor: actor(AN) })
        .await
        .expect("list");
    world
        .set_budget(&plan_key, 300_000)
        .await
        .expect("plan budget");
    world.set_budget(VALENTINE, 400_000).await.expect("budget");
    world.suggestion(&plan_key, true).await.expect("suggest");
    for answer in ["chosen", "self", "none"] {
        world
            .answer()
            .execute(AnswerGiftCommand {
                actor: actor(AN),
                occasion: plan_key.clone(),
                answer: answer.to_owned(),
            })
            .await
            .expect("answer");
    }

    assert_eq!(
        world.plans.writes(),
        [Write::Create, Write::SetGiftBudget(together)]
    );
    assert_eq!(world.plans.gift(together, AN), Some(300_000));
}

#[tokio::test]
async fn calendar_key_not_in_the_callers_calendar_is_not_found() {
    let world = World::single();
    let not_found = [
        // No birthday in An's notes yet; then not the noted day.
        "birthday-2027-05-03",
        // Single: no anniversary.
        "anniversary-2027-06-01",
        // Past, or more than 365 days ahead.
        "christmas-2025-12-24",
        "valentine-2028-02-14",
        // Casual dates are today only.
        "casual-2026-12-09",
        "casual-2026-12-11",
    ];
    for occasion in not_found {
        let err = world.set_budget(occasion, 1_000).await.expect_err(occasion);
        assert!(matches!(err, GiftsError::NotFound), "{occasion}: {err:?}");
    }
    world
        .notes
        .set_birthday(AN, PartnerBirthday::restore(3, 5, None).expect("birthday"))
        .await
        .expect("set birthday");
    world
        .set_budget("birthday-2027-05-03", 1_000)
        .await
        .expect("birthday");
    let err = world
        .set_budget("birthday-2027-05-04", 1_000)
        .await
        .expect_err("another day");
    assert!(matches!(err, GiftsError::NotFound), "{err:?}");
    // A plan nobody may see is unknown too.
    let err = world
        .set_budget(&format!("plan-{}", Uuid::from_u128(0xDEAD)), 1_000)
        .await
        .expect_err("unknown plan");
    assert!(matches!(err, GiftsError::NotFound), "{err:?}");

    let writes = world.occasions.writes();
    assert_eq!(writes.len(), 1, "only the noted birthday was written");
    assert_eq!(writes[0].key, key("birthday-2027-05-03"));
}

#[tokio::test]
async fn calendar_key_on_a_plan_day_uses_the_plan() {
    let world = World::single();
    // 12:00 in Vietnam on 14/2, and 19:00 on 25/12 (Christmas is one
    // occasion for 24 and 25/12).
    let valentine_plan = world
        .plan(AN, Mode::Surprise, "2027-02-14T05:00:00Z", Some(200_000))
        .await;
    let christmas_plan = world
        .plan(AN, Mode::Surprise, "2026-12-25T12:00:00Z", None)
        .await;
    let context = world.context();

    let built = context
        .build(actor(AN), key(VALENTINE), now())
        .await
        .expect("context");
    assert_eq!(built.key, OccasionKey::plan(valentine_plan));
    assert_eq!(built.budget_vnd, Some(200_000));
    assert_eq!(
        built.occasion_tag,
        Some(OccasionTag::Holiday(Holiday::Valentine))
    );
    assert_eq!(built.plan.as_ref().map(|p| p.plan_id), Some(valentine_plan));

    let built = context
        .build(actor(AN), key("christmas-2026-12-24"), now())
        .await
        .expect("context");
    assert_eq!(built.key, OccasionKey::plan(christmas_plan));
    // The plan's own key gets the tag of the occasion on its day.
    let built = context
        .build(actor(AN), OccasionKey::plan(christmas_plan), now())
        .await
        .expect("context");
    assert_eq!(
        built.occasion_tag,
        Some(OccasionTag::Holiday(Holiday::Christmas))
    );
    // "Không" answers the calendar occasion's reminder: no switch.
    let built = context
        .build_calendar(actor(AN), key(VALENTINE), now())
        .await
        .expect("context");
    assert_eq!(built.key, key(VALENTINE));
    assert_eq!(built.plan, None);

    // The budget goes to the plan, never to an occasion row.
    world.set_budget(VALENTINE, 450_000).await.expect("budget");
    assert_eq!(world.plans.gift(valentine_plan, AN), Some(450_000));
    assert!(world.occasions.writes().is_empty());
}

#[tokio::test]
async fn a_plan_evening_holds_every_calendar_occasion_on_its_day() {
    // The partner's birthday falls on Valentine's day: a plan that evening
    // is one occasion with both calendar keys (P49), whichever key it is
    // reached from.
    let world = World::single();
    world
        .notes
        .set_birthday(AN, PartnerBirthday::restore(14, 2, None).expect("birthday"))
        .await
        .expect("set birthday");
    let plan = world
        .plan(AN, Mode::Surprise, "2027-02-14T12:00:00Z", Some(200_000))
        .await;
    let context = world.context();
    let both = |built: &OccasionContext| {
        let mut keys = built.same_evening.clone();
        keys.sort_by_key(|key| key.to_string());
        keys
    };
    let expected = {
        let mut keys = vec![key("birthday-2027-02-14"), key(VALENTINE)];
        keys.sort_by_key(|key| key.to_string());
        keys
    };
    for from in [
        OccasionKey::plan(plan),
        key(VALENTINE),
        key("birthday-2027-02-14"),
    ] {
        let built = context
            .build(actor(AN), from, now())
            .await
            .expect("context");
        assert_eq!(built.key, OccasionKey::plan(plan));
        assert_eq!(both(&built), expected);
    }
}

#[tokio::test]
async fn a_changed_couple_builds_the_request_again_once() {
    let world = World::linked();
    world.occasions.fail_couple_check(1);
    assert_eq!(
        world.set_budget(TODAY, 1_000).await.expect("budget"),
        Some(1_000)
    );
    let methods: Vec<&str> = world.occasions.writes().iter().map(|w| w.method).collect();
    assert_eq!(methods, ["set_budget", "set_budget"]);

    world.occasions.fail_couple_check(2);
    let err = world.set_budget(TODAY, 2_000).await.expect_err("twice");
    assert!(matches!(err, GiftsError::Internal(_)), "{err:?}");
    assert_eq!(
        world
            .occasions
            .stored(AN, key(TODAY))
            .and_then(|s| s.budget_vnd),
        Some(1_000)
    );

    // A suggestion is counted once, however often it is built.
    world.ideas.insert(idea("Món A", (500, 1_000)));
    world.occasions.fail_couple_check(1);
    let gift = world.suggestion(TODAY, true).await.expect("suggest");
    assert!(gift.is_some());
    assert_eq!(world.attempts.recorded(), 1);

    world.occasions.fail_couple_check(1);
    world
        .answer()
        .execute(AnswerGiftCommand {
            actor: actor(AN),
            occasion: TODAY.to_owned(),
            answer: "chosen".to_owned(),
        })
        .await
        .expect("answer");
}

#[tokio::test]
async fn reminder_answers_are_refused_for_plan_and_casual_keys_before_any_read() {
    let world = World::linked();
    let plan_key = format!("plan-{}", Uuid::from_u128(0xABC));
    for occasion in [TODAY, plan_key.as_str()] {
        for answer in ["dismiss", "ready"] {
            let err = world
                .answer()
                .execute(AnswerGiftCommand {
                    actor: actor(AN),
                    occasion: occasion.to_owned(),
                    answer: answer.to_owned(),
                })
                .await
                .expect_err("not a reminder");
            let GiftsError::Validation(fields) = err else {
                panic!("{err:?}");
            };
            assert_eq!(fields["answer"], ["invalid"]);
        }
    }
    let err = world
        .answer()
        .execute(AnswerGiftCommand {
            actor: actor(AN),
            occasion: "not a key".to_owned(),
            answer: "maybe".to_owned(),
        })
        .await
        .expect_err("invalid");
    let GiftsError::Validation(fields) = err else {
        panic!("{err:?}");
    };
    assert_eq!(fields["occasion"], ["invalid"]);
    assert_eq!(fields["answer"], ["invalid_choice"]);
    assert!(world.couples.calls().is_empty());
    assert!(world.occasions.writes().is_empty());
}

#[tokio::test]
async fn debug_never_prints_keys_budgets_or_gifts() {
    let world = World::single();
    world
        .notes
        .set_birthday(
            AN,
            PartnerBirthday::restore(29, 11, None).expect("birthday"),
        )
        .await
        .expect("set birthday");
    world
        .ideas
        .insert(idea("Hộp quà bí mật", (123_000, 123_000)));
    world.set_budget("birthday-2026-11-29", 777_000).await.ok();
    world.set_budget(TODAY, 777_000).await.expect("budget");
    let context = world
        .context()
        .build(actor(AN), key(TODAY), now())
        .await
        .expect("context");
    let gift = world
        .suggestion(TODAY, true)
        .await
        .expect("suggest")
        .expect("gift");
    let command = SetOccasionBudgetCommand {
        actor: actor(AN),
        occasion: "birthday-2027-11-29".to_owned(),
        amount_vnd: Some(777_000),
    };
    let items = ListOccasionsHandler::new(world.context())
        .execute(ListOccasionsQuery { actor: actor(AN) })
        .await
        .expect("list");
    let debug = format!("{context:?} {gift:?} {command:?} {items:?}");
    for needle in ["2026", "2027", "11-29", "777", "Hộp quà", "123"] {
        assert!(!debug.contains(needle), "`{needle}` in {debug}");
    }
}
