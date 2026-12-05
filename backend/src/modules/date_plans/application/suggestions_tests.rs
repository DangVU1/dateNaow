//! Unit tests of `get_suggestions` (plan 3 Task 6) on in-memory fakes: the
//! origin of §7.1 step 1 (P34), tags from the viewer's own notes only, the
//! start time in Vietnam time, 404 / 409 / 429 like the other use cases.
//!
//! Origins are checked through what comes back, not through internals: the
//! places sit so that each origin finds a different one. `recommend` widens
//! to 10 km when fewer than 3 places pass, and every test place is more
//! than 10 km from every origin but its own.

use std::sync::Arc;

use chrono::{Duration, NaiveTime};
use uuid::Uuid;

use crate::modules::auth::application::services::attempt_limiter::AttemptLimiter;
use crate::modules::couples::application::get_my_nickname_for_partner::GetMyNicknameForPartnerHandler;
use crate::modules::couples::application::test_support::FakeCouples;
use crate::modules::date_plans::application::DatePlansError;
use crate::modules::date_plans::application::cancel_plan::{CancelPlanCommand, CancelPlanHandler};
use crate::modules::date_plans::application::create_plan::{CreatePlanCommand, CreatePlanHandler};
use crate::modules::date_plans::application::get_suggestions::{
    GetSuggestionsHandler, GetSuggestionsQuery,
};
use crate::modules::date_plans::application::set_location::{
    SetLocationCommand, SetLocationHandler,
};
use crate::modules::date_plans::application::test_support::{
    AN, BINH, CHI, FakeAttempts, FakeClock, FakeDatePlans, RecordingPlanEvents, t0, user,
};
use crate::modules::date_plans::domain::Areas;
use crate::modules::partner_notes::application::get_partner_tags::GetPartnerTagsHandler;
use crate::modules::partner_notes::application::test_support::{FakeNotes, analysis};
use crate::modules::places::application::PlaceCatalog;
use crate::modules::places::application::test_support::FakePlaces;
use crate::modules::places::domain::{
    Category, DayRange, GeoPoint, OpeningHours, Place, PlaceFields, Weights, midpoint,
};
use crate::modules::text_analysis::application::test_support::{FakeKeywords, FakeUnrecognized};
use crate::modules::text_analysis::domain::{KeywordKind, NewKeyword};
use crate::shared::actor::Actor;

type Repo = Arc<FakeDatePlans>;
type Places = Arc<FakePlaces>;
type Notes = Arc<FakeNotes>;
type Keywords = Arc<FakeKeywords>;
type Phrases = Arc<FakeUnrecognized>;
type Suggest = GetSuggestionsHandler<Repo, Places, Arc<FakeAttempts>, Notes, Keywords, Phrases>;

/// An's location: west of the city centre.
const AN_AT: (f64, f64) = (10.70, 106.60);
/// Bình's location: about 22 km east of An.
const BINH_AT: (f64, f64) = (10.70, 106.80);
/// Halfway between them, about 11 km from each.
const MIDDLE: (f64, f64) = (10.70, 106.70);
/// The area chosen for Bình on An's surprise plans.
const PARTNER_AREA: &str = "Thủ Đức";

struct Kit {
    repo: Repo,
    clock: Arc<FakeClock>,
    attempts: Arc<FakeAttempts>,
    places: Places,
    notes: Notes,
    create: CreatePlanHandler<Repo, Places, Arc<FakeCouples>>,
    cancel: CancelPlanHandler<Repo>,
    location: SetLocationHandler<Repo, Arc<FakeAttempts>>,
    suggest: Suggest,
}

fn kit() -> Kit {
    kit_with(FakeKeywords::small())
}

/// `kit()` with one place near An, one in the middle and one near Bình.
fn kit_with_places() -> Kit {
    let kit = kit();
    kit.places.insert(place(1, "Gần An", point(AN_AT)));
    kit.places.insert(place(2, "Ở giữa", point(MIDDLE)));
    kit.places.insert(place(3, "Gần Bình", point(BINH_AT)));
    kit
}

fn kit_with(keywords: Keywords) -> Kit {
    let repo = FakeDatePlans::new();
    let clock = FakeClock::at(t0());
    let attempts = FakeAttempts::new();
    let places = FakePlaces::new();
    let notes = FakeNotes::new();
    let catalog = Arc::new(PlaceCatalog::new(places.clone()));
    let limiter = || AttemptLimiter::new(attempts.clone(), clock.clone());
    let tags = Arc::new(GetPartnerTagsHandler::new(
        notes.clone(),
        analysis(keywords, FakeUnrecognized::new()),
    ));
    Kit {
        create: CreatePlanHandler::new(
            repo.clone(),
            catalog.clone(),
            Arc::new(GetMyNicknameForPartnerHandler::new(FakeCouples::new())),
            clock.clone(),
        ),
        cancel: CancelPlanHandler::new(repo.clone(), RecordingPlanEvents::new(), clock.clone()),
        location: SetLocationHandler::new(repo.clone(), limiter(), clock.clone()),
        suggest: GetSuggestionsHandler::new(
            repo.clone(),
            catalog,
            tags,
            limiter(),
            Weights::default(),
            clock.clone(),
        ),
        repo,
        clock,
        attempts,
        places,
        notes,
    }
}

fn point((lat, lng): (f64, f64)) -> GeoPoint {
    GeoPoint::new(lat, lng).expect("inside the city box")
}

/// 4.5★, 100k-200k per person (fits the 500k plan budget), no tags,
/// unknown hours.
fn place(id: u128, name: &str, at: GeoPoint) -> Place {
    Place {
        id: Uuid::from_u128(0x5000 + id),
        fields: PlaceFields {
            name: name.to_owned(),
            address: "địa chỉ".to_owned(),
            area: "Quận 1".to_owned(),
            location: at,
            price_min_vnd: 100_000,
            price_max_vnd: 200_000,
            rating_x10: 45,
            category: Category::Food,
            tags: Vec::new(),
            hours: OpeningHours::default(),
        },
        photo_file: None,
        hidden: false,
    }
}

/// Open every day from `opens` to `closes` (hours, Vietnam time).
fn open_daily(mut p: Place, opens: u32, closes: u32) -> Place {
    let time = |h| NaiveTime::from_hms_opt(h, 0, 0).expect("time");
    let ranges = (0..=6)
        .map(|weekday| DayRange {
            weekday,
            opens_at: time(opens),
            closes_at: time(closes),
        })
        .collect();
    p.fields.hours = OpeningHours::new(ranges).expect("valid hours");
    p
}

fn create(actor: Actor, mode: &str, partner_area: Option<&str>) -> CreatePlanCommand {
    CreatePlanCommand {
        actor,
        mode: mode.to_owned(),
        // Saturday 2026-12-12 12:00 UTC, 19:00 in Vietnam.
        starts_at: t0() + Duration::days(2),
        outing_budget_vnd: 500_000,
        gift_budget_vnd: None,
        partner_area: partner_area.map(str::to_owned),
    }
}

fn at(actor: Actor, plan_id: Uuid, (lat, lng): (f64, f64)) -> SetLocationCommand {
    SetLocationCommand {
        actor,
        plan_id,
        lat: Some(lat),
        lng: Some(lng),
        area: None,
    }
}

fn query(actor: Actor, plan_id: Uuid) -> GetSuggestionsQuery {
    GetSuggestionsQuery { actor, plan_id }
}

impl Kit {
    async fn plan(&self, actor: Actor, mode: &str, partner_area: Option<&str>) -> Uuid {
        self.create
            .execute(create(actor, mode, partner_area))
            .await
            .expect("create")
            .id
    }

    /// An and Bình linked; An's together plan.
    async fn together(&self) -> Uuid {
        self.repo.link(AN, BINH);
        self.plan(user(AN), "together", None).await
    }

    async fn set(&self, actor: Actor, plan_id: Uuid, where_: (f64, f64)) {
        self.location
            .execute(at(actor, plan_id, where_))
            .await
            .expect("set location");
    }

    async fn names(&self, actor: Actor, plan_id: Uuid) -> Vec<String> {
        self.suggest
            .execute(query(actor, plan_id))
            .await
            .expect("suggestions")
            .into_iter()
            .map(|p| p.fields.name)
            .collect()
    }

    async fn error(&self, actor: Actor, plan_id: Uuid) -> DatePlansError {
        self.suggest
            .execute(query(actor, plan_id))
            .await
            .expect_err("suggestions should fail")
    }
}

// ------------------------------------------------------------------ origin

#[tokio::test]
async fn uses_only_viewer_location_when_partner_has_none() {
    let kit = kit_with_places();
    let plan = kit.together().await;
    kit.set(user(AN), plan, AN_AT).await;
    assert_eq!(kit.names(user(AN), plan).await, ["Gần An"]);

    // The same for Bình when only Bình has a location.
    let kit = kit_with_places();
    let plan = kit.together().await;
    kit.set(user(BINH), plan, BINH_AT).await;
    assert_eq!(kit.names(user(BINH), plan).await, ["Gần Bình"]);
}

#[tokio::test]
async fn uses_midpoint_when_both_shared() {
    let kit = kit_with_places();
    let plan = kit.together().await;
    kit.set(user(AN), plan, AN_AT).await;
    kit.set(user(BINH), plan, BINH_AT).await;
    assert_eq!(kit.names(user(AN), plan).await, ["Ở giữa"]);
    assert_eq!(kit.names(user(BINH), plan).await, ["Ở giữa"]);
}

#[tokio::test]
async fn surprise_uses_partner_area_centre() {
    let kit = kit();
    let centre = Areas::centre(PARTNER_AREA).expect("known area");
    let middle = midpoint(&[point(AN_AT), centre]).expect("two points");
    kit.places.insert(place(1, "Gần An", point(AN_AT)));
    kit.places.insert(place(2, "Ở giữa", middle));
    kit.places.insert(place(3, "Thủ Đức", centre));
    // Linked, so a stored location of Bình would exist on a together plan;
    // the surprise plan must not use it.
    kit.repo.link(AN, BINH);
    let together = kit.plan(user(AN), "together", None).await;
    kit.set(user(BINH), together, BINH_AT).await;

    let with_area = kit.plan(user(AN), "surprise", Some(PARTNER_AREA)).await;
    kit.set(user(AN), with_area, AN_AT).await;
    assert_eq!(kit.names(user(AN), with_area).await, ["Ở giữa"]);

    // Without a partner area: the creator's location alone.
    let without_area = kit.plan(user(AN), "surprise", None).await;
    kit.set(user(AN), without_area, AN_AT).await;
    assert_eq!(kit.names(user(AN), without_area).await, ["Gần An"]);
}

#[tokio::test]
async fn missing_viewer_location_is_location_required() {
    let kit = kit_with_places();
    let plan = kit.together().await;
    // The limiter runs before the location check (as in `set_location`), so
    // every `LocationRequired` answer counts one attempt.
    let before = kit.attempts.recorded();
    assert!(matches!(
        kit.error(user(AN), plan).await,
        DatePlansError::LocationRequired
    ));
    assert_eq!(kit.attempts.recorded(), before + 1);
    // Only the partner has shared: still required for the viewer.
    kit.set(user(BINH), plan, BINH_AT).await;
    let before = kit.attempts.recorded();
    assert!(matches!(
        kit.error(user(AN), plan).await,
        DatePlansError::LocationRequired
    ));
    assert_eq!(kit.attempts.recorded(), before + 1);
    // A partner area does not stand in for the creator's own location.
    let surprise = kit.plan(user(AN), "surprise", Some(PARTNER_AREA)).await;
    let before = kit.attempts.recorded();
    assert!(matches!(
        kit.error(user(AN), surprise).await,
        DatePlansError::LocationRequired
    ));
    assert_eq!(kit.attempts.recorded(), before + 1);
}

// -------------------------------------------------------------------- tags

#[tokio::test]
async fn reads_tags_from_viewers_own_notes_only() {
    let keywords = FakeKeywords::with_entries(vec![
        NewKeyword::validate(
            KeywordKind::Context,
            "lãng mạn",
            None,
            &["lãng mạn".to_owned()],
            None,
        )
        .expect("valid keyword"),
        NewKeyword::validate(KeywordKind::Stopword, "thích", None, &[], None)
            .expect("valid keyword"),
    ]);
    let kit = kit_with(keywords);
    let middle = point(MIDDLE);
    kit.places.insert(place(1, "A bình thường", middle));
    let mut romantic = place(2, "Z lãng mạn", middle);
    romantic.fields.tags = vec!["lãng mạn".to_owned()];
    kit.places.insert(romantic);
    let plan = kit.together().await;
    kit.set(user(AN), plan, MIDDLE).await;
    kit.set(user(BINH), plan, MIDDLE).await;
    // An's note about Bình names a liked tag; Bình wrote none.
    kit.notes.seed(AN, "thích lãng mạn");

    assert_eq!(
        kit.names(user(AN), plan).await,
        ["Z lãng mạn", "A bình thường"]
    );
    assert_eq!(kit.notes.calls(), [("list", AN)]);

    // Bình's ranking ignores An's note: equal scores, so by name.
    assert_eq!(
        kit.names(user(BINH), plan).await,
        ["A bình thường", "Z lãng mạn"]
    );
    assert_eq!(kit.notes.calls(), [("list", AN), ("list", BINH)]);
}

// ------------------------------------------------------------- start time

#[tokio::test]
async fn opening_hours_are_read_in_vietnam_time() {
    let kit = kit();
    let middle = point(MIDDLE);
    // The plan starts at 12:00 UTC, 19:00 in Vietnam.
    kit.places
        .insert(open_daily(place(1, "Mở buổi tối", middle), 18, 22));
    kit.places
        .insert(open_daily(place(2, "Mở buổi trưa", middle), 10, 14));
    let plan = kit.together().await;
    kit.set(user(AN), plan, MIDDLE).await;
    assert_eq!(kit.names(user(AN), plan).await, ["Mở buổi tối"]);
}

// ------------------------------------------------------- 404, 409 and 429

#[tokio::test]
async fn plans_the_caller_may_not_see_are_not_found() {
    let kit = kit_with_places();
    let together = kit.together().await;
    let surprise = kit.plan(user(AN), "surprise", Some(PARTNER_AREA)).await;
    kit.set(user(AN), together, AN_AT).await;
    kit.set(user(AN), surprise, AN_AT).await;

    for (actor, plan) in [
        (user(BINH), surprise),
        (user(CHI), together),
        (user(CHI), surprise),
        (user(AN), Uuid::nil()),
        (user(AN), Uuid::from_u128(0xDEAD)),
    ] {
        assert!(
            matches!(kit.error(actor, plan).await, DatePlansError::NotFound),
            "{actor:?} on {plan}"
        );
    }
    // Checked before the limiter: nothing was counted. (The two location
    // updates above count under their own key.)
    assert_eq!(kit.attempts.recorded(), 2);
}

#[tokio::test]
async fn past_and_cancelled_plans_are_plan_closed() {
    let kit = kit_with_places();
    let past = kit.together().await;
    let cancelled = kit.plan(user(AN), "together", None).await;
    kit.set(user(AN), past, AN_AT).await;
    kit.set(user(AN), cancelled, AN_AT).await;
    let counted = kit.attempts.recorded();

    kit.repo.set_start(past, t0() - Duration::hours(1));
    kit.cancel
        .execute(CancelPlanCommand {
            actor: user(AN),
            plan_id: cancelled,
        })
        .await
        .expect("cancel");

    for plan in [past, cancelled] {
        for actor in [user(AN), user(BINH)] {
            assert!(matches!(
                kit.error(actor, plan).await,
                DatePlansError::PlanClosed
            ));
        }
    }
    assert_eq!(kit.attempts.recorded(), counted);
}

#[tokio::test]
async fn thirty_first_suggestion_in_ten_minutes_is_rate_limited() {
    let kit = kit_with_places();
    let plan = kit.together().await;
    let other = kit.plan(user(AN), "surprise", None).await;
    kit.set(user(AN), plan, AN_AT).await;
    kit.set(user(AN), other, AN_AT).await;
    kit.set(user(BINH), plan, BINH_AT).await;

    for _ in 0..30 {
        kit.names(user(AN), plan).await;
    }
    let limited = kit.error(user(AN), plan).await;
    assert!(
        matches!(limited, DatePlansError::RateLimited { retry_after_secs } if retry_after_secs > 0),
        "{limited:?}"
    );
    // Per person, over all plans; the partner has a counter of their own.
    assert!(matches!(
        kit.error(user(AN), other).await,
        DatePlansError::RateLimited { .. }
    ));
    assert_eq!(kit.names(user(BINH), plan).await, ["Ở giữa"]);

    kit.clock
        .advance(Duration::minutes(10) + Duration::seconds(1));
    assert_eq!(kit.names(user(AN), plan).await, ["Ở giữa"]);
}
