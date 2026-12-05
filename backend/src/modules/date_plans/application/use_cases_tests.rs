//! Unit tests of the date plan use cases (plan 3 Task 5) on in-memory
//! fakes: validation before storage, 404 for plans the caller may not see,
//! 409 `plan_closed` for every write on history, the chat limit on real
//! edits only (DECISIONS #41), and `PlanEvents` exactly per P42.

use std::sync::Arc;

use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::modules::auth::application::services::attempt_limiter::AttemptLimiter;
use crate::modules::couples::application::get_my_nickname_for_partner::GetMyNicknameForPartnerHandler;
use crate::modules::couples::application::test_support::{
    Call as CouplesCall, FakeCouples, an_with_bo,
};
use crate::modules::couples::domain::{CoupleView, PartnerNickname};
use crate::modules::date_plans::application::cancel_plan::{CancelPlanCommand, CancelPlanHandler};
use crate::modules::date_plans::application::create_plan::{CreatePlanCommand, CreatePlanHandler};
use crate::modules::date_plans::application::get_plan::{GetPlanHandler, GetPlanQuery};
use crate::modules::date_plans::application::list_plans::{ListPlansHandler, ListPlansQuery};
use crate::modules::date_plans::application::set_gift_budget::{
    SetGiftBudgetCommand, SetGiftBudgetHandler,
};
use crate::modules::date_plans::application::set_location::{
    SetLocationCommand, SetLocationHandler,
};
use crate::modules::date_plans::application::test_support::{
    AN, BINH, CHI, Event, FakeAttempts, FakeClock, FakeDatePlans, RecordingPlanEvents, Write,
    admin, t0, user,
};
use crate::modules::date_plans::application::update_plan::{UpdatePlanCommand, UpdatePlanHandler};
use crate::modules::date_plans::application::watch_plan::{WatchPlanHandler, WatchPlanQuery};
use crate::modules::date_plans::application::{Author, DatePlansError, ItemBody, PlanDetail};
use crate::modules::date_plans::domain::{Areas, LocationSource, Mode, SystemEvent};
use crate::modules::places::application::PlaceCatalog;
use crate::modules::places::application::test_support::FakePlaces;
use crate::shared::actor::Actor;
use crate::shared::error::FieldErrors;

type Repo = Arc<FakeDatePlans>;
type Places = Arc<FakePlaces>;
type Couples = Arc<FakeCouples>;

/// Every use case on one fake repository, clock, attempt store and event
/// recorder.
struct Kit {
    repo: Repo,
    clock: Arc<FakeClock>,
    attempts: Arc<FakeAttempts>,
    events: Arc<RecordingPlanEvents>,
    /// The couples side of every plan detail: the viewer's nickname for
    /// the partner (`partner_label`).
    couples: Couples,
    create: CreatePlanHandler<Repo, Places, Couples>,
    list: ListPlansHandler<Repo, Places>,
    get: GetPlanHandler<Repo, Places, Couples>,
    update: UpdatePlanHandler<Repo, Places, Arc<FakeAttempts>, Couples>,
    cancel: CancelPlanHandler<Repo>,
    gift: SetGiftBudgetHandler<Repo>,
    location: SetLocationHandler<Repo, Arc<FakeAttempts>>,
}

fn kit() -> Kit {
    let repo = FakeDatePlans::new();
    let clock = FakeClock::at(t0());
    let attempts = FakeAttempts::new();
    let events = RecordingPlanEvents::new();
    let couples = FakeCouples::new();
    let nicknames = Arc::new(GetMyNicknameForPartnerHandler::new(couples.clone()));
    let catalog = Arc::new(PlaceCatalog::new(FakePlaces::new()));
    let limiter = || AttemptLimiter::new(attempts.clone(), clock.clone());
    Kit {
        create: CreatePlanHandler::new(
            repo.clone(),
            catalog.clone(),
            nicknames.clone(),
            clock.clone(),
        ),
        list: ListPlansHandler::new(repo.clone(), catalog.clone(), clock.clone()),
        get: GetPlanHandler::new(repo.clone(), catalog.clone(), nicknames.clone()),
        update: UpdatePlanHandler::new(
            repo.clone(),
            catalog,
            nicknames,
            limiter(),
            events.clone(),
            clock.clone(),
        ),
        cancel: CancelPlanHandler::new(repo.clone(), events.clone(), clock.clone()),
        gift: SetGiftBudgetHandler::new(repo.clone(), clock.clone()),
        location: SetLocationHandler::new(repo.clone(), limiter(), clock.clone()),
        repo,
        clock,
        attempts,
        events,
        couples,
    }
}

fn create(actor: Actor, mode: &str, starts_in: Duration) -> CreatePlanCommand {
    CreatePlanCommand {
        actor,
        mode: mode.to_owned(),
        starts_at: t0() + starts_in,
        outing_budget_vnd: 500_000,
        gift_budget_vnd: None,
        partner_area: None,
    }
}

fn update(actor: Actor, plan_id: Uuid) -> UpdatePlanCommand {
    UpdatePlanCommand {
        actor,
        plan_id,
        starts_at: None,
        outing_budget_vnd: None,
        partner_area: None,
    }
}

fn budget(actor: Actor, plan_id: Uuid, vnd: i64) -> UpdatePlanCommand {
    UpdatePlanCommand {
        outing_budget_vnd: Some(vnd),
        ..update(actor, plan_id)
    }
}

fn gift(actor: Actor, plan_id: Uuid, vnd: Option<i64>) -> SetGiftBudgetCommand {
    SetGiftBudgetCommand {
        actor,
        plan_id,
        amount_vnd: vnd,
    }
}

fn area(actor: Actor, plan_id: Uuid, name: &str) -> SetLocationCommand {
    SetLocationCommand {
        actor,
        plan_id,
        lat: None,
        lng: None,
        area: Some(name.to_owned()),
    }
}

fn point(actor: Actor, plan_id: Uuid, lat: f64, lng: f64) -> SetLocationCommand {
    SetLocationCommand {
        actor,
        plan_id,
        lat: Some(lat),
        lng: Some(lng),
        area: None,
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
    /// An and Bình linked; returns An's plan of `mode`, starting in 3 days.
    async fn linked_plan(&self, mode: &str) -> PlanDetail {
        self.repo.link(AN, BINH);
        self.create
            .execute(create(user(AN), mode, Duration::days(3)))
            .await
            .expect("create")
    }
}

// ---------------------------------------------------------------- create

#[tokio::test]
async fn create_together_without_couple_is_not_linked() {
    let k = kit();
    let err = k
        .create
        .execute(create(user(AN), "together", Duration::days(3)))
        .await
        .expect_err("no couple");
    assert!(matches!(err, DatePlansError::NotLinked), "{err:?}");
    assert!(k.repo.writes().is_empty());

    // A surprise plan works without a couple.
    let plan = k
        .create
        .execute(create(user(AN), "surprise", Duration::days(3)))
        .await
        .expect("surprise");
    assert_eq!(plan.mode, Mode::Surprise);
    assert_eq!(plan.partner_location_set, None);

    // Linked: a together plan works and Bình sees it.
    k.repo.link(AN, BINH);
    let plan = k
        .create
        .execute(create(user(AN), "together", Duration::days(3)))
        .await
        .expect("together");
    assert_eq!(plan.partner_location_set, Some(false));
    let seen = k
        .get
        .execute(GetPlanQuery {
            actor: user(BINH),
            plan_id: plan.id,
        })
        .await
        .expect("partner sees it");
    assert_eq!(seen.id, plan.id);
}

#[tokio::test]
async fn create_rejects_past_time_and_more_than_one_year_ahead() {
    let k = kit();
    for starts_in in [Duration::zero(), -Duration::minutes(1), Duration::days(366)] {
        let err = k
            .create
            .execute(create(user(AN), "surprise", starts_in))
            .await
            .expect_err("out of range");
        assert_eq!(codes(&fields(err), "starts_at"), ["out_of_range"]);
    }
    // At the edges.
    let latest: DateTime<Utc> = "2027-12-10T12:00:00Z".parse().expect("valid");
    for starts_at in [t0() + Duration::seconds(1), latest] {
        k.create
            .execute(CreatePlanCommand {
                starts_at,
                ..create(user(AN), "surprise", Duration::zero())
            })
            .await
            .expect("inside the window");
    }
    // Every bad field is reported at once, and nothing is stored.
    let before = k.repo.writes().len();
    let err = k
        .create
        .execute(CreatePlanCommand {
            outing_budget_vnd: 10,
            gift_budget_vnd: Some(-1),
            ..create(user(AN), "date", -Duration::days(1))
        })
        .await
        .expect_err("invalid");
    let fields = fields(err);
    assert_eq!(codes(&fields, "mode"), ["invalid_choice"]);
    assert_eq!(codes(&fields, "starts_at"), ["out_of_range"]);
    assert_eq!(codes(&fields, "outing_budget_vnd"), ["out_of_range"]);
    assert_eq!(codes(&fields, "gift_budget_vnd"), ["out_of_range"]);
    assert_eq!(k.repo.writes().len(), before);
}

#[tokio::test]
async fn partner_area_only_for_surprise_and_must_be_known() {
    let k = kit();
    k.repo.link(AN, BINH);
    let with_area = |mode: &str, name: &str| CreatePlanCommand {
        partner_area: Some(name.to_owned()),
        ..create(user(AN), mode, Duration::days(3))
    };

    let err = k
        .create
        .execute(with_area("together", "Quận 1"))
        .await
        .expect_err("together");
    assert_eq!(codes(&fields(err), "partner_area"), ["not_allowed"]);
    for unknown in ["Quận 2", "quận 1", "Thủ Đức (Quận 2, 9 cũ)", ""] {
        let err = k
            .create
            .execute(with_area("surprise", unknown))
            .await
            .expect_err("unknown area");
        assert_eq!(codes(&fields(err), "partner_area"), ["invalid_choice"]);
    }
    let plan = k
        .create
        .execute(with_area("surprise", "Thủ Đức"))
        .await
        .expect("known area");
    assert_eq!(plan.partner_area.as_deref(), Some("Thủ Đức"));

    // Changing it later: surprise only, known names only, `None` clears.
    let set = |name: Option<&str>| UpdatePlanCommand {
        partner_area: Some(name.map(str::to_owned)),
        ..update(user(AN), plan.id)
    };
    let err = k
        .update
        .execute(set(Some("Hà Nội")))
        .await
        .expect_err("unknown");
    assert_eq!(codes(&fields(err), "partner_area"), ["invalid_choice"]);
    let changed = k.update.execute(set(Some("Quận 7"))).await.expect("set");
    assert_eq!(changed.partner_area.as_deref(), Some("Quận 7"));
    let cleared = k.update.execute(set(None)).await.expect("clear");
    assert_eq!(cleared.partner_area, None);

    let together = k
        .create
        .execute(create(user(AN), "together", Duration::days(3)))
        .await
        .expect("together");
    let err = k
        .update
        .execute(UpdatePlanCommand {
            partner_area: Some(Some("Quận 1".to_owned())),
            ..update(user(BINH), together.id)
        })
        .await
        .expect_err("together has no area");
    assert!(matches!(err, DatePlansError::WrongMode), "{err:?}");
}

// --------------------------------------------------------- partner label

/// An's couples view of the couple `couple_id`, with her nickname for Bình.
fn an_names_binh(couple_id: Uuid, nickname: &str) -> Option<CoupleView> {
    Some(CoupleView {
        couple_id,
        partner_nickname: PartnerNickname::parse(nickname).expect("valid"),
        ..an_with_bo()
    })
}

#[tokio::test]
async fn every_plan_detail_shows_the_viewers_nickname_on_a_together_plan() {
    let k = kit();
    let couple_id = k.repo.link(AN, BINH);
    k.couples.set_couple(an_names_binh(couple_id, "Gấu"));
    let together = k
        .create
        .execute(create(user(AN), "together", Duration::days(3)))
        .await
        .expect("together");
    assert_eq!(together.partner_label.as_deref(), Some("Gấu"), "create");

    let read = k
        .get
        .execute(GetPlanQuery {
            actor: user(AN),
            plan_id: together.id,
        })
        .await
        .expect("get");
    assert_eq!(read.partner_label.as_deref(), Some("Gấu"), "get");

    let updated = k
        .update
        .execute(budget(user(AN), together.id, 600_000))
        .await
        .expect("update");
    assert_eq!(updated.partner_label.as_deref(), Some("Gấu"), "update");
    // Each time asked for the viewer, in the plan's own couple.
    assert_eq!(
        k.couples.calls(),
        vec![CouplesCall::NicknameForPartner(AN, couple_id); 3]
    );
}

#[tokio::test]
async fn no_partner_label_on_surprise_or_earlier_couple_plans() {
    let k = kit();
    let old_couple = k.repo.link(AN, BINH);
    k.couples.set_couple(an_names_binh(old_couple, "Gấu"));
    // A surprise plan never asks couples at all, not even on create.
    let surprise = k
        .create
        .execute(create(user(AN), "surprise", Duration::days(3)))
        .await
        .expect("surprise");
    assert_eq!(surprise.partner_label, None);
    assert!(k.couples.calls().is_empty(), "{:?}", k.couples.calls());
    let old_plan = k
        .create
        .execute(create(user(AN), "together", Duration::days(3)))
        .await
        .expect("together");
    assert_eq!(old_plan.partner_label.as_deref(), Some("Gấu"));

    k.repo.unlink(old_couple);
    let new_couple = k.repo.link(AN, BINH);
    k.couples.set_couple(an_names_binh(new_couple, "Gấu mới"));
    let get = |plan_id| {
        k.get.execute(GetPlanQuery {
            actor: user(AN),
            plan_id,
        })
    };
    let read = get(surprise.id).await.expect("surprise");
    assert_eq!(read.partner_label, None);
    // A plan of the earlier couple: the new couple's nickname is not shown.
    let read = get(old_plan.id).await.expect("history");
    assert_eq!(read.partner_label, None);
    assert_eq!(
        k.couples.calls(),
        vec![CouplesCall::NicknameForPartner(AN, old_couple); 2],
        "only the together plan asked, both times for its own couple"
    );
}

// ------------------------------------------------------------ visibility

#[tokio::test]
async fn plans_the_caller_may_not_see_are_not_found_everywhere() {
    let k = kit();
    let surprise = k.linked_plan("surprise").await;
    let together = k
        .create
        .execute(create(user(AN), "together", Duration::days(4)))
        .await
        .expect("together");
    let unknown = Uuid::from_u128(0xDEAD);

    // Bình on An's surprise plan, Chi (also as an admin) on anything.
    let cases = [
        (user(BINH), surprise.id),
        (user(CHI), together.id),
        (admin(CHI), together.id),
        (admin(CHI), surprise.id),
        (user(AN), unknown),
    ];
    for (actor, plan_id) in cases {
        let results = [
            k.get.execute(GetPlanQuery { actor, plan_id }).await.err(),
            k.update
                .execute(budget(actor, plan_id, 600_000))
                .await
                .err(),
            k.cancel
                .execute(CancelPlanCommand { actor, plan_id })
                .await
                .err(),
            k.gift.execute(gift(actor, plan_id, Some(1))).await.err(),
            k.location
                .execute(area(actor, plan_id, "Quận 1"))
                .await
                .err(),
        ];
        for (n, err) in results.into_iter().enumerate() {
            assert!(
                matches!(err, Some(DatePlansError::NotFound)),
                "{actor:?} on {plan_id}, call {n}: {err:?}"
            );
        }
    }
    let creates = k.repo.writes().len();
    assert_eq!(creates, 2, "only the two creates reached storage");
    assert!(k.events.events().is_empty());
    assert_eq!(k.attempts.recorded(), 0, "nothing was counted");

    let list = k
        .list
        .execute(ListPlansQuery {
            actor: user(BINH),
            scope: None,
            page: None,
            per_page: None,
        })
        .await
        .expect("list");
    assert_eq!(
        list.items.iter().map(|p| p.id).collect::<Vec<_>>(),
        [together.id]
    );
}

// --------------------------------------------------------------- history

#[tokio::test]
async fn every_write_on_past_plan_is_plan_closed() {
    let k = kit();
    let together = k.linked_plan("together").await;
    let surprise = k
        .create
        .execute(create(user(AN), "surprise", Duration::days(3)))
        .await
        .expect("surprise");
    let writes = k.repo.writes().len();
    // The start time comes: both plans are history.
    k.repo.set_start(together.id, t0() + Duration::hours(1));
    k.repo.set_start(surprise.id, t0() + Duration::hours(1));
    k.clock.advance(Duration::hours(1));

    for (actor, plan_id) in [
        (user(AN), together.id),
        (user(BINH), together.id),
        (user(AN), surprise.id),
    ] {
        let results = [
            k.update
                .execute(budget(actor, plan_id, 600_000))
                .await
                .err(),
            // Even a PATCH that would change nothing.
            k.update.execute(update(actor, plan_id)).await.err(),
            k.cancel
                .execute(CancelPlanCommand { actor, plan_id })
                .await
                .err(),
            k.gift.execute(gift(actor, plan_id, Some(1))).await.err(),
            k.gift.execute(gift(actor, plan_id, None)).await.err(),
            k.location
                .execute(point(actor, plan_id, 10.77, 106.70))
                .await
                .err(),
        ];
        for (n, err) in results.into_iter().enumerate() {
            assert!(
                matches!(err, Some(DatePlansError::PlanClosed)),
                "{actor:?} on {plan_id}, call {n}: {err:?}"
            );
        }
        // History stays readable.
        k.get
            .execute(GetPlanQuery { actor, plan_id })
            .await
            .expect("readable");
    }
    assert_eq!(k.repo.writes().len(), writes, "nothing was written");
    assert!(k.events.events().is_empty());
    assert_eq!(k.attempts.recorded(), 0);
}

#[tokio::test]
async fn writes_on_a_cancelled_plan_are_plan_closed_and_cancel_is_idempotent() {
    let k = kit();
    let plan = k.linked_plan("together").await;
    k.location
        .execute(area(user(BINH), plan.id, "Quận 3"))
        .await
        .expect("location");

    k.cancel
        .execute(CancelPlanCommand {
            actor: user(BINH),
            plan_id: plan.id,
        })
        .await
        .expect("cancel");
    assert_eq!(k.events.events(), [Event::Cancelled(vec![plan.id])]);
    assert_eq!(k.repo.location(plan.id, BINH), None, "locations deleted");

    // Again, by either partner: Ok, nothing written, nobody told again.
    for actor in [user(AN), user(BINH)] {
        k.cancel
            .execute(CancelPlanCommand {
                actor,
                plan_id: plan.id,
            })
            .await
            .expect("idempotent");
    }
    // Still idempotent after its start time.
    k.clock.advance(Duration::days(5));
    k.cancel
        .execute(CancelPlanCommand {
            actor: user(AN),
            plan_id: plan.id,
        })
        .await
        .expect("idempotent later");
    assert_eq!(k.events.events().len(), 1);
    assert_eq!(
        k.repo
            .writes()
            .iter()
            .filter(|w| matches!(w, Write::Cancel(_)))
            .count(),
        1
    );

    let err = k
        .gift
        .execute(gift(user(AN), plan.id, Some(1)))
        .await
        .expect_err("closed");
    assert!(matches!(err, DatePlansError::PlanClosed), "{err:?}");
}

#[tokio::test]
async fn together_plan_of_an_unlinked_couple_is_closed() {
    let k = kit();
    let couple = k.repo.link(AN, BINH);
    let plan = k
        .create
        .execute(create(user(AN), "together", Duration::days(3)))
        .await
        .expect("together");
    k.repo.unlink(couple);
    // Still visible to both as history; writes are refused by the
    // repository under its lock. (The real unlink also cancels such plans,
    // P41; this fake only ends the couple, so the lock check is covered.)
    k.get
        .execute(GetPlanQuery {
            actor: user(BINH),
            plan_id: plan.id,
        })
        .await
        .expect("visible");
    let err = k
        .gift
        .execute(gift(user(BINH), plan.id, Some(1)))
        .await
        .expect_err("closed");
    assert!(matches!(err, DatePlansError::PlanClosed), "{err:?}");
}

// ---------------------------------------------------------------- events

#[tokio::test]
async fn gift_budget_and_location_changes_emit_no_event() {
    let k = kit();
    let plan = k.linked_plan("together").await;

    let stored = k
        .gift
        .execute(gift(user(AN), plan.id, Some(4_444_444)))
        .await
        .expect("gift");
    assert_eq!(stored, Some(4_444_444));
    let stored = k
        .gift
        .execute(gift(user(BINH), plan.id, Some(0)))
        .await
        .expect("gift");
    assert_eq!(stored, Some(0));
    k.location
        .execute(point(user(AN), plan.id, 10.77649, 106.70351))
        .await
        .expect("gps");
    k.location
        .execute(area(user(BINH), plan.id, "Gò Vấp"))
        .await
        .expect("area");
    assert!(k.events.events().is_empty(), "{:?}", k.events.events());

    // Each sees their own budget and only a flag for the other's location.
    let mine = k
        .get
        .execute(GetPlanQuery {
            actor: user(AN),
            plan_id: plan.id,
        })
        .await
        .expect("An");
    assert_eq!(mine.my_gift_budget_vnd, Some(4_444_444));
    assert!(mine.my_location_set);
    assert_eq!(mine.partner_location_set, Some(true));
    let theirs = k
        .get
        .execute(GetPlanQuery {
            actor: user(BINH),
            plan_id: plan.id,
        })
        .await
        .expect("Bình");
    assert_eq!(theirs.my_gift_budget_vnd, Some(0));

    // Stored as P33 says: GPS rounded, an area as its centre.
    let gps = k.repo.location(plan.id, AN).expect("An's location");
    assert_eq!(gps.source(), LocationSource::Gps);
    assert_eq!((gps.point().lat, gps.point().lng), (10.78, 106.70));
    let chosen = k.repo.location(plan.id, BINH).expect("Bình's location");
    assert_eq!(chosen.source(), LocationSource::Area);
    assert_eq!(Some(chosen.point()), Areas::centre("Gò Vấp"));

    // Deleting a budget: `None`, still no event.
    let stored = k
        .gift
        .execute(gift(user(AN), plan.id, None))
        .await
        .expect("delete");
    assert_eq!(stored, None);
    assert_eq!(k.repo.gift(plan.id, AN), None);
    assert_eq!(k.repo.gift(plan.id, BINH), Some(0));

    // Cancelling is the one that tells listeners.
    k.cancel
        .execute(CancelPlanCommand {
            actor: user(AN),
            plan_id: plan.id,
        })
        .await
        .expect("cancel");
    assert_eq!(k.events.events(), [Event::Cancelled(vec![plan.id])]);
}

#[tokio::test]
async fn update_emits_changed_after_a_real_change_only() {
    let k = kit();
    let plan = k.linked_plan("together").await;

    // Same values, or nothing at all: no event, no line, not counted.
    for command in [
        update(user(BINH), plan.id),
        budget(user(BINH), plan.id, 500_000),
        UpdatePlanCommand {
            starts_at: Some(plan.starts_at),
            ..update(user(AN), plan.id)
        },
    ] {
        k.update.execute(command).await.expect("no-op");
    }
    assert!(k.events.events().is_empty());
    assert_eq!(k.attempts.recorded(), 0);
    assert_eq!(k.repo.item_count(plan.id), 0);

    let edited = k
        .update
        .execute(budget(user(BINH), plan.id, 800_000))
        .await
        .expect("edit");
    assert_eq!(edited.outing_budget_vnd, 800_000);
    assert_eq!(k.events.events(), [Event::Changed(plan.id)]);
    assert_eq!(k.attempts.recorded(), 1);
    // Bình's answer shows the line as his own.
    let line = edited.items.last().expect("system line");
    assert_eq!(line.author, Some(Author::Me));
    assert!(matches!(
        line.body,
        ItemBody::System(SystemEvent::BudgetChanged)
    ));
    let seen = k
        .get
        .execute(GetPlanQuery {
            actor: user(AN),
            plan_id: plan.id,
        })
        .await
        .expect("An");
    assert_eq!(seen.items[0].author, Some(Author::Partner));
}

// ------------------------------------------------- limits (#41, P33, P44)

#[tokio::test]
async fn update_counts_against_the_chat_limit_only_when_something_changes() {
    let k = kit();
    let plan = k.linked_plan("together").await;

    for n in 0..60 {
        let vnd = if n % 2 == 0 { 600_000 } else { 700_000 };
        k.update
            .execute(budget(user(BINH), plan.id, vnd))
            .await
            .expect("within the limit");
        // A no-op in between is never counted.
        k.update
            .execute(budget(user(BINH), plan.id, vnd))
            .await
            .expect("no-op");
    }
    assert_eq!(k.attempts.recorded(), 60);
    let writes = k.repo.writes().len();
    let events = k.events.events().len();

    let err = k
        .update
        .execute(budget(user(BINH), plan.id, 900_000))
        .await
        .expect_err("61st change");
    assert!(
        matches!(
            err,
            DatePlansError::RateLimited {
                retry_after_secs: 600
            }
        ),
        "{err:?}"
    );
    assert_eq!(k.repo.writes().len(), writes, "nothing was written");
    assert_eq!(k.events.events().len(), events, "nobody was told");
    assert_eq!(k.repo.plan(plan.id).outing_budget_vnd, 700_000);

    // A PATCH that changes nothing still answers; An has her own counter.
    k.update
        .execute(budget(user(BINH), plan.id, 700_000))
        .await
        .expect("no-op while limited");
    k.update
        .execute(budget(user(AN), plan.id, 900_000))
        .await
        .expect("An's counter");
    // Ten minutes later Bình may edit again.
    k.clock
        .advance(Duration::minutes(10) + Duration::seconds(1));
    k.update
        .execute(budget(user(BINH), plan.id, 1_000_000))
        .await
        .expect("window passed");
}

#[tokio::test]
async fn location_updates_are_limited_per_person_and_plan() {
    let k = kit();
    let plan = k.linked_plan("together").await;
    let other = k
        .create
        .execute(create(user(AN), "together", Duration::days(4)))
        .await
        .expect("other plan");

    for _ in 0..10 {
        k.location
            .execute(area(user(AN), plan.id, "Quận 1"))
            .await
            .expect("within the limit");
    }
    let err = k
        .location
        .execute(area(user(AN), plan.id, "Quận 3"))
        .await
        .expect_err("11th");
    assert!(
        matches!(
            err,
            DatePlansError::RateLimited {
                retry_after_secs: 3600
            }
        ),
        "{err:?}"
    );
    assert_eq!(
        k.repo.location(plan.id, AN).map(|l| l.point()),
        Areas::centre("Quận 1"),
        "the refused update stored nothing"
    );
    k.location
        .execute(area(user(AN), other.id, "Quận 3"))
        .await
        .expect("another plan");
    k.location
        .execute(area(user(BINH), plan.id, "Quận 3"))
        .await
        .expect("another person");

    // Invalid bodies are refused before anything is counted.
    let before = k.attempts.recorded();
    for command in [
        SetLocationCommand {
            area: Some("Quận 1".to_owned()),
            ..point(user(BINH), plan.id, 10.77, 106.70)
        },
        SetLocationCommand {
            area: None,
            ..area(user(BINH), plan.id, "")
        },
        point(user(BINH), plan.id, 21.0, 105.8),
    ] {
        let err = k.location.execute(command).await.expect_err("invalid");
        assert!(matches!(err, DatePlansError::Validation(_)), "{err:?}");
    }
    assert_eq!(k.attempts.recorded(), before);
}

// ------------------------------------------------------------------ list

#[tokio::test]
async fn list_validates_scope_and_page() {
    let k = kit();
    let err = k
        .list
        .execute(ListPlansQuery {
            actor: user(AN),
            scope: Some("soon".to_owned()),
            page: Some("x".to_owned()),
            per_page: None,
        })
        .await
        .expect_err("invalid");
    let fields = fields(err);
    assert_eq!(codes(&fields, "scope"), ["invalid_choice"]);
    assert_eq!(codes(&fields, "page"), ["invalid"]);

    let plan = k.linked_plan("together").await;
    k.cancel
        .execute(CancelPlanCommand {
            actor: user(AN),
            plan_id: plan.id,
        })
        .await
        .expect("cancel");
    let query = |scope: &str| ListPlansQuery {
        actor: user(BINH),
        scope: Some(scope.to_owned()),
        page: None,
        per_page: None,
    };
    let upcoming = k.list.execute(query("upcoming")).await.expect("upcoming");
    assert_eq!(upcoming.total, 0);
    let past = k.list.execute(query("past")).await.expect("past");
    assert_eq!(past.items.len(), 1);
    assert_eq!(past.items[0].confirmed_place_name, None);
}

// ---------------------------------------------------------------- watch

impl Kit {
    async fn watch(&self, actor: Actor, plan_id: Uuid) -> Result<(), DatePlansError> {
        WatchPlanHandler::new(self.repo.clone(), self.clock.clone())
            .execute(WatchPlanQuery { actor, plan_id })
            .await
    }
}

#[tokio::test]
async fn only_people_who_see_an_upcoming_plan_may_watch_it() {
    let k = kit();
    let together = k.linked_plan("together").await;
    let surprise = k
        .create
        .execute(create(user(AN), "surprise", Duration::days(3)))
        .await
        .expect("surprise");

    for (actor, plan) in [
        (user(AN), together.id),
        (user(BINH), together.id),
        (user(AN), surprise.id),
    ] {
        k.watch(actor, plan).await.expect("may watch");
    }
    // The partner on a surprise plan, a stranger, an admin, no such plan:
    // all `NotFound`, like reading the plan.
    for (actor, plan) in [
        (user(BINH), surprise.id),
        (user(CHI), together.id),
        (admin(CHI), together.id),
        (user(AN), Uuid::new_v4()),
    ] {
        let err = k.watch(actor, plan).await.expect_err("may not watch");
        assert!(matches!(err, DatePlansError::NotFound), "{err:?}");
    }
    assert!(k.repo.writes().iter().all(|w| matches!(w, Write::Create)));
    assert!(k.events.events().is_empty());
}

#[tokio::test]
async fn past_and_cancelled_plans_cannot_be_watched() {
    let k = kit();
    let plan = k.linked_plan("together").await;
    let cancelled = k
        .create
        .execute(create(user(AN), "together", Duration::days(3)))
        .await
        .expect("create");
    k.cancel
        .execute(CancelPlanCommand {
            actor: user(AN),
            plan_id: cancelled.id,
        })
        .await
        .expect("cancel");
    for actor in [user(AN), user(BINH)] {
        let err = k.watch(actor, cancelled.id).await.expect_err("cancelled");
        assert!(matches!(err, DatePlansError::PlanClosed), "{err:?}");
    }

    // Up to its start time it is upcoming; from then on, history.
    k.clock.advance(Duration::days(3) - Duration::seconds(1));
    k.watch(user(BINH), plan.id).await.expect("still upcoming");
    k.clock.advance(Duration::seconds(1));
    let err = k.watch(user(BINH), plan.id).await.expect_err("past");
    assert!(matches!(err, DatePlansError::PlanClosed), "{err:?}");
}
