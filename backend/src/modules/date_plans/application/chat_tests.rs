//! Unit tests of the place-picking chat use cases (plan 3 Task 7) on
//! in-memory fakes: only the partner answers a pick (P36), accepting
//! confirms the card and declining keeps an earlier confirmation, the chat
//! limit is counted before the body is checked (P35, P44), and
//! `PlanEvents::changed` is sent only after a write has been stored (P42).

use std::sync::{Arc, Mutex};

use chrono::Duration;
use uuid::Uuid;

use crate::modules::auth::application::services::attempt_limiter::AttemptLimiter;
use crate::modules::couples::application::get_my_nickname_for_partner::GetMyNicknameForPartnerHandler;
use crate::modules::couples::application::test_support::{
    Call as CouplesCall, FakeCouples, bo_with_an,
};
use crate::modules::couples::domain::{CoupleView, PartnerNickname};
use crate::modules::date_plans::application::add_item::{AddItemCommand, AddItemHandler};
use crate::modules::date_plans::application::confirm_surprise::{
    ConfirmSurpriseCommand, ConfirmSurpriseHandler,
};
use crate::modules::date_plans::application::create_plan::{CreatePlanCommand, CreatePlanHandler};
use crate::modules::date_plans::application::get_plan::{GetPlanHandler, GetPlanQuery};
use crate::modules::date_plans::application::propose_pick::{
    ProposePickCommand, ProposePickHandler,
};
use crate::modules::date_plans::application::respond_pick::{
    RespondPickCommand, RespondPickHandler,
};
use crate::modules::date_plans::application::test_support::{
    AN, BINH, CHI, Event, FakeAttempts, FakeClock, FakeDatePlans, RecordingPlanEvents, Write,
    admin, t0, user,
};
use crate::modules::date_plans::application::withdraw_pick::{
    WithdrawPickCommand, WithdrawPickHandler,
};
use crate::modules::date_plans::application::{
    Author, DatePlansError, ItemBody, PlanDetail, PlanEvents,
};
use crate::modules::date_plans::domain::{QuickReply, SystemEvent};
use crate::modules::places::application::PlaceCatalog;
use crate::modules::places::application::test_support::FakePlaces;
use crate::shared::actor::Actor;
use crate::shared::error::FieldErrors;

type Repo = Arc<FakeDatePlans>;
type Places = Arc<FakePlaces>;
type Attempts = Arc<FakeAttempts>;
type Couples = Arc<FakeCouples>;

/// The chat use cases on one fake repository, clock, attempt store and
/// event sink.
struct Kit {
    repo: Repo,
    clock: Arc<FakeClock>,
    attempts: Attempts,
    /// The couples side of every plan detail (`partner_label`).
    couples: Couples,
    create: CreatePlanHandler<Repo, Places, Couples>,
    get: GetPlanHandler<Repo, Places, Couples>,
    add: AddItemHandler<Repo, Places, Attempts>,
    propose: ProposePickHandler<Repo, Attempts>,
    respond: RespondPickHandler<Repo, Places, Couples>,
    withdraw: WithdrawPickHandler<Repo>,
    confirm: ConfirmSurpriseHandler<Repo, Places, Attempts, Couples>,
}

fn kit_with(repo: Repo, events: Arc<dyn PlanEvents>) -> Kit {
    let clock = FakeClock::at(t0());
    let attempts = FakeAttempts::new();
    let catalog = Arc::new(PlaceCatalog::new(FakePlaces::new()));
    let limiter = || AttemptLimiter::new(attempts.clone(), clock.clone());
    let couples = FakeCouples::new();
    let nicknames = Arc::new(GetMyNicknameForPartnerHandler::new(couples.clone()));
    Kit {
        create: CreatePlanHandler::new(
            repo.clone(),
            catalog.clone(),
            nicknames.clone(),
            clock.clone(),
        ),
        get: GetPlanHandler::new(repo.clone(), catalog.clone(), nicknames.clone()),
        add: AddItemHandler::new(
            repo.clone(),
            catalog.clone(),
            limiter(),
            events.clone(),
            clock.clone(),
        ),
        propose: ProposePickHandler::new(repo.clone(), limiter(), events.clone(), clock.clone()),
        respond: RespondPickHandler::new(
            repo.clone(),
            catalog.clone(),
            nicknames.clone(),
            events.clone(),
            clock.clone(),
        ),
        withdraw: WithdrawPickHandler::new(repo.clone(), events.clone(), clock.clone()),
        confirm: ConfirmSurpriseHandler::new(
            repo.clone(),
            catalog,
            nicknames,
            limiter(),
            events,
            clock.clone(),
        ),
        repo,
        clock,
        attempts,
        couples,
    }
}

fn kit() -> (Kit, Arc<RecordingPlanEvents>) {
    let events = RecordingPlanEvents::new();
    (kit_with(FakeDatePlans::new(), events.clone()), events)
}

/// A line body with every field empty; tests set the one they need.
fn line(actor: Actor, plan_id: Uuid) -> AddItemCommand {
    AddItemCommand {
        actor,
        plan_id,
        place_id: None,
        custom_name: None,
        custom_address: None,
        quick_code: None,
    }
}

fn custom(actor: Actor, plan_id: Uuid, name: &str) -> AddItemCommand {
    AddItemCommand {
        custom_name: Some(name.to_owned()),
        custom_address: Some("1 Lê Lợi".to_owned()),
        ..line(actor, plan_id)
    }
}

fn quick(actor: Actor, plan_id: Uuid, code: &str) -> AddItemCommand {
    AddItemCommand {
        quick_code: Some(code.to_owned()),
        ..line(actor, plan_id)
    }
}

fn pick(actor: Actor, plan_id: Uuid, item_id: Uuid) -> ProposePickCommand {
    ProposePickCommand {
        actor,
        plan_id,
        item_id,
    }
}

fn answer(actor: Actor, plan_id: Uuid, pick_id: Uuid, accept: bool) -> RespondPickCommand {
    RespondPickCommand {
        actor,
        plan_id,
        pick_id,
        accept,
    }
}

fn fields(error: DatePlansError) -> FieldErrors {
    match error {
        DatePlansError::Validation(fields) => fields,
        other => panic!("expected Validation, got {other:?}"),
    }
}

fn codes(fields: &FieldErrors, field: &str) -> Vec<String> {
    fields.get(field).cloned().unwrap_or_default()
}

impl Kit {
    /// An and Bình linked; An's plan of `mode`, starting in 3 days.
    async fn linked_plan(&self, mode: &str) -> PlanDetail {
        self.repo.link(AN, BINH);
        self.create
            .execute(CreatePlanCommand {
                actor: user(AN),
                mode: mode.to_owned(),
                starts_at: t0() + Duration::days(3),
                outing_budget_vnd: 500_000,
                gift_budget_vnd: None,
                partner_area: None,
            })
            .await
            .expect("create")
    }

    /// A custom place card by `actor`; its id.
    async fn card(&self, actor: Actor, plan_id: Uuid, name: &str) -> Uuid {
        self.add
            .execute(custom(actor, plan_id, name))
            .await
            .expect("card")
            .id
    }

    async fn view(&self, actor: Actor, plan_id: Uuid) -> PlanDetail {
        self.get
            .execute(GetPlanQuery { actor, plan_id })
            .await
            .expect("visible")
    }
}

#[tokio::test]
async fn proposer_cannot_respond_to_own_pick() {
    let (k, _) = kit();
    let plan = k.linked_plan("together").await;
    let card = k.card(user(AN), plan.id, "Quán An").await;
    let proposed = k
        .propose
        .execute(pick(user(AN), plan.id, card))
        .await
        .expect("propose");
    assert_eq!(proposed.item_id, card);
    assert_eq!(proposed.proposed_by, Author::Me);

    for accept in [true, false] {
        let err = k
            .respond
            .execute(answer(user(AN), plan.id, proposed.id, accept))
            .await
            .expect_err("own pick");
        assert!(matches!(err, DatePlansError::NotYourTurn), "{err:?}");
    }
    // Someone who may not see the plan learns nothing (P31: never 403).
    for actor in [user(CHI), admin(CHI)] {
        let err = k
            .respond
            .execute(answer(actor, plan.id, proposed.id, true))
            .await
            .expect_err("stranger");
        assert!(matches!(err, DatePlansError::NotFound), "{err:?}");
    }
    assert!(
        !k.repo
            .writes()
            .iter()
            .any(|w| matches!(w, Write::RespondPick(_))),
        "nothing was answered"
    );
    let seen = k.view(user(BINH), plan.id).await;
    let pending = seen.pending_pick.expect("still pending");
    assert_eq!(pending.id, proposed.id);
    assert_eq!(pending.proposed_by, Author::Partner);

    k.respond
        .execute(answer(user(BINH), plan.id, proposed.id, true))
        .await
        .expect("the partner answers");
}

#[tokio::test]
async fn accept_sets_confirmed_item_and_adds_system_item() {
    let (k, _) = kit();
    let plan = k.linked_plan("together").await;
    let card = k.card(user(AN), plan.id, "Quán An").await;
    let proposed = k
        .propose
        .execute(pick(user(AN), plan.id, card))
        .await
        .expect("propose");

    let accepted = k
        .respond
        .execute(answer(user(BINH), plan.id, proposed.id, true))
        .await
        .expect("accept");
    assert_eq!(accepted.id, plan.id);
    assert_eq!(accepted.confirmed_item_id, Some(card));
    assert_eq!(accepted.pending_pick, None);
    // "Chốt kèo!" is written by the one who accepted.
    let last = accepted.items.last().expect("system line");
    assert_eq!(last.author, Some(Author::Me));
    assert!(matches!(
        last.body,
        ItemBody::System(SystemEvent::Confirmed)
    ));

    let an_view = k.view(user(AN), plan.id).await;
    assert_eq!(an_view.confirmed_item_id, Some(card));
    assert_eq!(
        an_view.items.last().expect("system line").author,
        Some(Author::Partner)
    );
    // The pick is answered: a second answer finds nothing.
    let err = k
        .respond
        .execute(answer(user(BINH), plan.id, proposed.id, false))
        .await
        .expect_err("answered");
    assert!(matches!(err, DatePlansError::NotFound), "{err:?}");
}

#[tokio::test]
async fn answer_and_confirm_carry_the_viewers_partner_label() {
    let (k, _) = kit();
    let couple_id = k.repo.link(AN, BINH);
    // Bình's own nickname for An (the fake answers for its one viewer).
    k.couples.set_couple(Some(CoupleView {
        couple_id,
        partner_nickname: PartnerNickname::parse("Mèo").expect("valid"),
        ..bo_with_an()
    }));
    let create = |mode: &str| {
        k.create.execute(CreatePlanCommand {
            actor: user(AN),
            mode: mode.to_owned(),
            starts_at: t0() + Duration::days(3),
            outing_budget_vnd: 500_000,
            gift_budget_vnd: None,
            partner_area: None,
        })
    };
    let plan = create("together").await.expect("together");
    let card = k.card(user(AN), plan.id, "Quán An").await;
    let proposed = k
        .propose
        .execute(pick(user(AN), plan.id, card))
        .await
        .expect("propose");
    let accepted = k
        .respond
        .execute(answer(user(BINH), plan.id, proposed.id, true))
        .await
        .expect("accept");
    assert_eq!(accepted.partner_label.as_deref(), Some("Mèo"));
    assert_eq!(
        k.couples.calls().last(),
        Some(&CouplesCall::NicknameForPartner(BINH, couple_id))
    );

    // Confirming a surprise place: no label, and couples is never asked.
    let surprise = create("surprise").await.expect("surprise");
    let asked = k.couples.calls().len();
    let confirmed = k
        .confirm
        .execute(ConfirmSurpriseCommand {
            actor: user(AN),
            plan_id: surprise.id,
            place_id: None,
            custom_name: Some("Quán bất ngờ".to_owned()),
            custom_address: Some("1 Pasteur".to_owned()),
        })
        .await
        .expect("confirm");
    assert_eq!(confirmed.partner_label, None);
    assert_eq!(k.couples.calls().len(), asked);
}

#[tokio::test]
async fn decline_keeps_previous_confirmation() {
    let (k, _) = kit();
    let plan = k.linked_plan("together").await;
    let first = k.card(user(AN), plan.id, "Quán Một").await;
    let second = k.card(user(BINH), plan.id, "Quán Hai").await;
    let round = k
        .propose
        .execute(pick(user(AN), plan.id, first))
        .await
        .expect("propose");
    k.respond
        .execute(answer(user(BINH), plan.id, round.id, true))
        .await
        .expect("accept");

    // "Chọn lại": Bình proposes another card and An declines it.
    let again = k
        .propose
        .execute(pick(user(BINH), plan.id, second))
        .await
        .expect("propose again");
    let declined = k
        .respond
        .execute(answer(user(AN), plan.id, again.id, false))
        .await
        .expect("decline");
    assert_eq!(
        declined.confirmed_item_id,
        Some(first),
        "earlier place stays"
    );
    assert_eq!(declined.pending_pick, None);
    let last = declined.items.last().expect("system line");
    assert_eq!(last.author, Some(Author::Me));
    assert!(matches!(
        last.body,
        ItemBody::System(SystemEvent::PickDeclined)
    ));

    // Both may pick again; accepting replaces the place.
    let third = k
        .propose
        .execute(pick(user(AN), plan.id, second))
        .await
        .expect("new round");
    let accepted = k
        .respond
        .execute(answer(user(BINH), plan.id, third.id, true))
        .await
        .expect("accept");
    assert_eq!(accepted.confirmed_item_id, Some(second));
}

#[tokio::test]
async fn add_item_counts_attempt_before_validation() {
    let (k, _) = kit();
    let plan = k.linked_plan("together").await;

    // Invalid bodies are refused, but each counts as an attempt.
    let err = k
        .add
        .execute(quick(user(AN), plan.id, "hello"))
        .await
        .expect_err("unknown code");
    assert_eq!(codes(&fields(err), "quick_code"), ["invalid"]);
    assert_eq!(k.attempts.recorded(), 1);
    let mixed = AddItemCommand {
        quick_code: Some("too_far".to_owned()),
        ..custom(user(AN), plan.id, "Nhà")
    };
    let err = k.add.execute(mixed).await.expect_err("two shapes");
    assert_eq!(codes(&fields(err), "content"), ["exactly_one"]);
    let err = k
        .add
        .execute(line(user(AN), plan.id))
        .await
        .expect_err("no shape");
    assert_eq!(codes(&fields(err), "content"), ["exactly_one"]);
    let err = k
        .add
        .execute(custom(user(AN), plan.id, &"a".repeat(101)))
        .await
        .expect_err("too long");
    assert_eq!(codes(&fields(err), "custom_name"), ["too_long"]);
    assert_eq!(k.attempts.recorded(), 4);
    // Proposals count too, before the line is checked.
    let err = k
        .propose
        .execute(pick(user(AN), plan.id, Uuid::new_v4()))
        .await
        .expect_err("no such line");
    assert_eq!(codes(&fields(err), "item_id"), ["invalid"]);
    assert_eq!(k.attempts.recorded(), 5);
    assert!(k.repo.writes().len() == 1, "only the plan was written");

    // A plan the user may not see, a wrong mode or a closed plan answers
    // before the limit: nothing is counted.
    let before = k.attempts.recorded();
    let err = k
        .add
        .execute(quick(user(CHI), plan.id, "too_far"))
        .await
        .expect_err("stranger");
    assert!(matches!(err, DatePlansError::NotFound), "{err:?}");
    let surprise = k
        .create
        .execute(CreatePlanCommand {
            actor: user(AN),
            mode: "surprise".to_owned(),
            starts_at: t0() + Duration::days(3),
            outing_budget_vnd: 500_000,
            gift_budget_vnd: None,
            partner_area: None,
        })
        .await
        .expect("surprise");
    let err = k
        .add
        .execute(quick(user(AN), surprise.id, "too_far"))
        .await
        .expect_err("wrong mode");
    assert!(matches!(err, DatePlansError::WrongMode), "{err:?}");
    let err = k
        .add
        .execute(quick(user(BINH), surprise.id, "too_far"))
        .await
        .expect_err("partner's surprise");
    assert!(matches!(err, DatePlansError::NotFound), "{err:?}");
    assert_eq!(k.attempts.recorded(), before);

    // At the limit even an invalid body answers 429, not 422.
    for _ in k.attempts.recorded()..60 {
        k.add
            .execute(quick(user(AN), plan.id, QuickReply::LetMeLook.as_str()))
            .await
            .expect("within the limit");
    }
    let lines = k.repo.item_count(plan.id);
    for command in [
        quick(user(AN), plan.id, "hello"),
        quick(user(AN), plan.id, "too_far"),
    ] {
        let err = k.add.execute(command).await.expect_err("over the limit");
        assert!(
            matches!(
                err,
                DatePlansError::RateLimited {
                    retry_after_secs: 600
                }
            ),
            "{err:?}"
        );
    }
    let err = k
        .confirm
        .execute(ConfirmSurpriseCommand {
            actor: user(AN),
            plan_id: surprise.id,
            place_id: None,
            custom_name: Some("Nhà".to_owned()),
            custom_address: Some("1 A".to_owned()),
        })
        .await
        .expect_err("confirm counts too");
    assert!(matches!(err, DatePlansError::RateLimited { .. }), "{err:?}");
    assert_eq!(k.repo.item_count(plan.id), lines, "nothing was written");
    assert_eq!(k.repo.item_count(surprise.id), 0);

    // Ten minutes later An may write again.
    k.clock
        .advance(Duration::minutes(10) + Duration::seconds(1));
    k.add
        .execute(quick(user(AN), plan.id, "too_far"))
        .await
        .expect("window passed");
}

/// Records each `changed` call with the number of writes the repository
/// had stored at that moment, so a test can tell the event came after the
/// write.
struct CommitChecker {
    repo: Repo,
    seen: Mutex<Vec<(Uuid, usize)>>,
}

impl CommitChecker {
    fn seen(&self) -> Vec<(Uuid, usize)> {
        self.seen.lock().expect("seen mutex").clone()
    }
}

impl PlanEvents for CommitChecker {
    fn changed(&self, plan_id: Uuid) {
        let writes = self.repo.writes().len();
        self.seen
            .lock()
            .expect("seen mutex")
            .push((plan_id, writes));
    }

    fn cancelled(&self, _plan_ids: &[Uuid]) {
        panic!("no chat action cancels a plan");
    }
}

#[tokio::test]
async fn successful_actions_notify_plan_events_after_commit() {
    let repo = FakeDatePlans::new();
    let checker = Arc::new(CommitChecker {
        repo: repo.clone(),
        seen: Mutex::new(Vec::new()),
    });
    let k = kit_with(repo, checker.clone());
    let plan = k.linked_plan("together").await;
    let surprise = k
        .create
        .execute(CreatePlanCommand {
            actor: user(AN),
            mode: "surprise".to_owned(),
            starts_at: t0() + Duration::days(3),
            outing_budget_vnd: 500_000,
            gift_budget_vnd: None,
            partner_area: None,
        })
        .await
        .expect("surprise");
    assert!(checker.seen().is_empty(), "creating tells nobody here");

    // Every successful action: the event comes after its write is stored.
    let card = k.card(user(AN), plan.id, "Quán An").await;
    let p1 = k
        .propose
        .execute(pick(user(AN), plan.id, card))
        .await
        .expect("propose");
    k.respond
        .execute(answer(user(BINH), plan.id, p1.id, false))
        .await
        .expect("decline");
    let p2 = k
        .propose
        .execute(pick(user(BINH), plan.id, card))
        .await
        .expect("propose");
    k.withdraw
        .execute(WithdrawPickCommand {
            actor: user(BINH),
            plan_id: plan.id,
            pick_id: p2.id,
        })
        .await
        .expect("withdraw");
    k.confirm
        .execute(ConfirmSurpriseCommand {
            actor: user(AN),
            plan_id: surprise.id,
            place_id: None,
            custom_name: Some("Nhà".to_owned()),
            custom_address: Some("1 A".to_owned()),
        })
        .await
        .expect("confirm");

    let writes = k.repo.writes();
    let seen = checker.seen();
    assert_eq!(seen.len(), 6, "{seen:?}");
    let expected_writes = [
        Write::AddItem(plan.id),
        Write::ProposePick(plan.id),
        Write::RespondPick(plan.id),
        Write::ProposePick(plan.id),
        Write::WithdrawPick(plan.id),
        Write::ConfirmSurprise(surprise.id),
    ];
    for ((plan_id, stored), expected) in seen.iter().zip(&expected_writes) {
        // The write this event is about was already stored, and was the
        // last one.
        assert_eq!(&writes[stored - 1], expected, "{seen:?} / {writes:?}");
        let event_plan = match expected {
            Write::ConfirmSurprise(id)
            | Write::AddItem(id)
            | Write::ProposePick(id)
            | Write::RespondPick(id)
            | Write::WithdrawPick(id) => *id,
            other => panic!("unexpected write {other:?}"),
        };
        assert_eq!(*plan_id, event_plan);
    }

    // Failures and no-ops tell nobody.
    let before = checker.seen().len();
    k.withdraw
        .execute(WithdrawPickCommand {
            actor: user(BINH),
            plan_id: plan.id,
            pick_id: p2.id,
        })
        .await
        .expect("withdrawn already: idempotent");
    let p3 = k
        .propose
        .execute(pick(user(AN), plan.id, card))
        .await
        .expect("propose");
    let after_propose = checker.seen().len();
    assert_eq!(after_propose, before + 1);
    let err = k
        .propose
        .execute(pick(user(BINH), plan.id, card))
        .await
        .expect_err("pending");
    assert!(matches!(err, DatePlansError::PickPending), "{err:?}");
    let err = k
        .withdraw
        .execute(WithdrawPickCommand {
            actor: user(BINH),
            plan_id: plan.id,
            pick_id: p3.id,
        })
        .await
        .expect_err("not the proposer");
    assert!(matches!(err, DatePlansError::NotYourTurn), "{err:?}");
    let err = k
        .add
        .execute(quick(user(AN), plan.id, "hello"))
        .await
        .expect_err("invalid");
    assert!(matches!(err, DatePlansError::Validation(_)), "{err:?}");
    assert_eq!(checker.seen().len(), after_propose);
}

/// The recorder of the other tests sees exactly the `changed` events.
#[tokio::test]
async fn chat_events_are_changed_only() {
    let (k, events) = kit();
    let plan = k.linked_plan("together").await;
    let card = k.card(user(BINH), plan.id, "Quán Bình").await;
    let proposed = k
        .propose
        .execute(pick(user(BINH), plan.id, card))
        .await
        .expect("propose");
    k.respond
        .execute(answer(user(AN), plan.id, proposed.id, true))
        .await
        .expect("accept");
    assert_eq!(
        events.events(),
        [
            Event::Changed(plan.id),
            Event::Changed(plan.id),
            Event::Changed(plan.id)
        ]
    );
}
