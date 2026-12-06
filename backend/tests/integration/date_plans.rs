//! Date plans. Task 4: the PostgreSQL repository. Visibility is part of
//! every query (P31), the chat sequence is assigned under the plan's row
//! lock, one pending pick per plan is enforced by the database (P36, P40),
//! and locations and gift budgets are per person (P32, P33). Task 5: the
//! REST API of plans, private gift budgets and locations, and the bounds
//! on system lines of DECISIONS #41.

use axum::http::{StatusCode, header};
use chrono::{DateTime, Duration, Utc};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::users::domain::{Email, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use datenaow::shared::actor::Role;

use crate::common::{CapturedLogs, TestApp, TestResponse, default_start};

use datenaow::modules::date_plans::domain::{
    Areas, Budget, CancelOutcome, CancelReason, ConfirmedPlace, CustomPlace, DatePlanRepoError,
    DatePlanRepository, ItemContent, ListScope, LocationFlags, MAX_ITEMS_PER_PLAN, Mode,
    NewDatePlan, PickStatus, PlanChanges, PlanListEntry, PlanLocation, PlanStatus, QuickReply,
    SystemEvent, Viewer,
};
use datenaow::modules::date_plans::infrastructure::PgDatePlanRepository;
use datenaow::modules::places::domain::GeoPoint;
use datenaow::shared::pagination::Page;

/// "Now" of every test: 2026-12-10T12:00:00Z.
fn now() -> DateTime<Utc> {
    "2026-12-10T12:00:00Z".parse().expect("valid timestamp")
}

async fn user(pool: &PgPool, email: &str) -> Uuid {
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO users (email, password_hash) VALUES ($1, 'x') RETURNING id",
    )
    .bind(email)
    .fetch_one(pool)
    .await
    .expect("insert user")
}

/// Links `a` and `b` directly in the tables, like a redeem does.
async fn link(pool: &PgPool, a: Uuid, b: Uuid) -> Uuid {
    let couple =
        sqlx::query_scalar::<_, Uuid>("INSERT INTO couples (linked_at) VALUES ($1) RETURNING id")
            .bind(now() - Duration::days(30))
            .fetch_one(pool)
            .await
            .expect("insert couple");
    for member in [a, b] {
        sqlx::query("INSERT INTO couple_members (couple_id, user_id) VALUES ($1, $2)")
            .bind(couple)
            .bind(member)
            .execute(pool)
            .await
            .expect("insert member");
    }
    couple
}

/// Ends the couple for both members, like an unlink does (without the
/// date plan part, which is Task 8).
async fn unlink(pool: &PgPool, couple: Uuid) {
    sqlx::query("UPDATE couples SET unlinked_at = $2 WHERE id = $1")
        .bind(couple)
        .bind(now())
        .execute(pool)
        .await
        .expect("end couple");
    sqlx::query("UPDATE couple_members SET left_at = $2 WHERE couple_id = $1")
        .bind(couple)
        .bind(now())
        .execute(pool)
        .await
        .expect("leave couple");
}

async fn place(pool: &PgPool, name: &str, hidden: bool) -> Uuid {
    sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO places (name, address, district, lat, lng, price_min_vnd,
                               price_max_vnd, rating_x10, category, search_text, hidden_at)
           VALUES ($1, '1 Pasteur', 'Quận 1', 10.77, 106.70, 100000, 200000, 45, 'cafe',
                   $1, CASE WHEN $2 THEN now() ELSE NULL END)
           RETURNING id"#,
    )
    .bind(name)
    .bind(hidden)
    .fetch_one(pool)
    .await
    .expect("insert place")
}

fn outing(vnd: i64) -> Budget {
    Budget::outing(vnd).expect("valid outing budget")
}

fn gift(vnd: i64) -> Budget {
    Budget::gift(vnd).expect("valid gift budget")
}

fn new_plan(creator: Uuid, mode: Mode, starts_in: Duration) -> NewDatePlan {
    NewDatePlan {
        creator_id: creator,
        mode,
        starts_at: now() + starts_in,
        outing_budget: outing(500_000),
        partner_area: None,
        gift_budget: None,
    }
}

/// A plan created at `now() - 1 day` that started at `now() - 1 hour`, for
/// history tests (creation in the past is a use-case rule, not a table rule).
async fn past_plan(pool: &PgPool, repo: &PgDatePlanRepository, creator: Uuid, mode: Mode) -> Uuid {
    let plan = repo
        .create(&new_plan(creator, mode, Duration::days(2)), now())
        .await
        .expect("create plan");
    sqlx::query("UPDATE date_plans SET starts_at = $2 WHERE id = $1")
        .bind(plan.id)
        .bind(now() - Duration::hours(1))
        .execute(pool)
        .await
        .expect("move plan into the past");
    plan.id
}

struct Couple {
    an: Uuid,
    binh: Uuid,
    stranger: Uuid,
    couple: Uuid,
}

async fn couple(pool: &PgPool) -> Couple {
    let an = user(pool, "an@example.com").await;
    let binh = user(pool, "binh@example.com").await;
    let stranger = user(pool, "chi@example.com").await;
    let couple = link(pool, an, binh).await;
    Couple {
        an,
        binh,
        stranger,
        couple,
    }
}

fn first_page() -> Page {
    Page::new(None, None).expect("default page")
}

fn point(lat: f64, lng: f64) -> GeoPoint {
    GeoPoint::new(lat, lng).expect("point inside the Saigon box")
}

async fn pending_count(pool: &PgPool, plan: Uuid) -> i64 {
    sqlx::query_scalar::<_, i64>(
        "SELECT count(*) FROM date_plan_picks WHERE plan_id = $1 AND status = 'pending'",
    )
    .bind(plan)
    .fetch_one(pool)
    .await
    .expect("count pending picks")
}

async fn location_rows(pool: &PgPool, plan: Uuid) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM date_plan_locations WHERE plan_id = $1")
        .bind(plan)
        .fetch_one(pool)
        .await
        .expect("count locations")
}

// ---------------------------------------------------------------- create

#[sqlx::test]
async fn repo_create_stores_couple_only_when_linked(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;

    let together = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("together plan");
    assert_eq!(together.couple_id, Some(c.couple));
    assert_eq!(together.creator_id, c.an);
    assert_eq!(together.mode, Mode::Together);
    assert_eq!(together.status, PlanStatus::Active);
    assert_eq!(together.outing_budget_vnd, 500_000);
    assert_eq!(together.confirmed_item_id, None);

    // A surprise plan of a linked user keeps the couple, so unlinking can
    // cancel it later (P41).
    let mut surprise = new_plan(c.binh, Mode::Surprise, Duration::days(3));
    surprise.partner_area = Areas::find("Quận 3");
    surprise.gift_budget = Some(gift(300_000));
    let surprise = repo.create(&surprise, now()).await.expect("surprise plan");
    assert_eq!(surprise.couple_id, Some(c.couple));
    assert_eq!(surprise.partner_area.as_deref(), Some("Quận 3"));
    assert_eq!(
        repo.my_gift_budget(surprise.id, c.binh)
            .await
            .expect("read"),
        Some(gift(300_000))
    );

    // Single user: surprise works without a couple, together does not.
    let single = repo
        .create(
            &new_plan(c.stranger, Mode::Surprise, Duration::days(3)),
            now(),
        )
        .await
        .expect("single surprise");
    assert_eq!(single.couple_id, None);
    let err = repo
        .create(
            &new_plan(c.stranger, Mode::Together, Duration::days(3)),
            now(),
        )
        .await
        .expect_err("together needs a couple");
    assert!(matches!(err, DatePlanRepoError::NotLinked), "{err:?}");

    // After unlinking, together is refused again.
    unlink(&pool, c.couple).await;
    let err = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect_err("unlinked");
    assert!(matches!(err, DatePlanRepoError::NotLinked), "{err:?}");
    let after = repo
        .create(&new_plan(c.an, Mode::Surprise, Duration::days(3)), now())
        .await
        .expect("surprise after unlink");
    assert_eq!(after.couple_id, None);
}

// ------------------------------------------------------------ visibility

#[sqlx::test]
async fn repo_get_for_viewer_hides_surprise_from_partner(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Surprise, Duration::days(3)), now())
        .await
        .expect("surprise plan");

    let (seen, viewer) = repo
        .get_for_viewer(plan.id, c.an)
        .await
        .expect("query")
        .expect("creator sees it");
    assert_eq!(seen, plan);
    assert_eq!(viewer, Viewer::Creator);
    for other in [c.binh, c.stranger] {
        assert!(
            repo.get_for_viewer(plan.id, other)
                .await
                .expect("query")
                .is_none()
        );
    }
    assert!(
        repo.get_for_viewer(Uuid::new_v4(), c.an)
            .await
            .expect("query")
            .is_none()
    );
}

#[sqlx::test]
async fn repo_together_is_visible_to_current_and_former_members_only(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let plan = past_plan(&pool, &repo, c.an, Mode::Together).await;

    let check = |expected: [(Uuid, Option<Viewer>); 3]| {
        let repo = &repo;
        async move {
            for (user, viewer) in expected {
                let got = repo
                    .get_for_viewer(plan, user)
                    .await
                    .expect("query")
                    .map(|(_, viewer)| viewer);
                assert_eq!(got, viewer, "user {user}");
            }
        }
    };
    check([
        (c.an, Some(Viewer::Creator)),
        (c.binh, Some(Viewer::CouplePartner)),
        (c.stranger, None),
    ])
    .await;

    // History stays with both after unlinking, and a new partner of An
    // does not see it.
    unlink(&pool, c.couple).await;
    let new_partner = user(&pool, "dung@example.com").await;
    link(&pool, c.an, new_partner).await;
    check([
        (c.an, Some(Viewer::Creator)),
        (c.binh, Some(Viewer::CouplePartner)),
        (new_partner, None),
    ])
    .await;
}

// ------------------------------------------------------------------ list

#[sqlx::test]
async fn repo_list_splits_scopes_orders_and_respects_visibility(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let later = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(5)), now())
        .await
        .expect("later")
        .id;
    let sooner = repo
        .create(&new_plan(c.binh, Mode::Together, Duration::days(1)), now())
        .await
        .expect("sooner")
        .id;
    let surprise = repo
        .create(&new_plan(c.an, Mode::Surprise, Duration::days(2)), now())
        .await
        .expect("surprise")
        .id;
    let cancelled = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("to cancel")
        .id;
    repo.cancel(cancelled, c.an, now()).await.expect("cancel");
    let old = past_plan(&pool, &repo, c.an, Mode::Together).await;
    sqlx::query("UPDATE date_plans SET starts_at = $2 WHERE id = $1")
        .bind(old)
        .bind(now() - Duration::days(10))
        .execute(&pool)
        .await
        .expect("older");
    let recent = past_plan(&pool, &repo, c.binh, Mode::Together).await;

    let ids = |plans: Vec<PlanListEntry>| plans.into_iter().map(|e| e.plan.id).collect::<Vec<_>>();

    let (upcoming, total) = repo
        .list_for_user(c.an, ListScope::Upcoming, now(), first_page())
        .await
        .expect("list");
    assert_eq!(ids(upcoming), vec![sooner, surprise, later]);
    assert_eq!(total, 3);
    // Past: newest first; a cancelled upcoming plan is history too.
    let (past, total) = repo
        .list_for_user(c.an, ListScope::Past, now(), first_page())
        .await
        .expect("list");
    assert_eq!(ids(past), vec![cancelled, recent, old]);
    assert_eq!(total, 3);

    // Bình never sees An's surprise plan.
    let (upcoming, total) = repo
        .list_for_user(c.binh, ListScope::Upcoming, now(), first_page())
        .await
        .expect("list");
    assert_eq!(ids(upcoming), vec![sooner, later]);
    assert_eq!(total, 2);
    let (none, total) = repo
        .list_for_user(c.stranger, ListScope::Upcoming, now(), first_page())
        .await
        .expect("list");
    assert!(none.is_empty());
    assert_eq!(total, 0);

    // Pagination keeps the total of all pages.
    let page = Page::new(Some(2), Some(2)).expect("page");
    let (second, total) = repo
        .list_for_user(c.an, ListScope::Upcoming, now(), page)
        .await
        .expect("list");
    assert_eq!(ids(second), vec![later]);
    assert_eq!(total, 3);
}

// ------------------------------------------------------- update / cancel

#[sqlx::test]
async fn repo_update_changes_fields_and_logs_system_items_for_together(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan");

    let new_start = now() + Duration::days(4);
    let updated = repo
        .update(
            plan.id,
            c.binh,
            &PlanChanges {
                starts_at: Some(new_start),
                outing_budget: Some(outing(800_000)),
                partner_area: None,
            },
            now(),
        )
        .await
        .expect("partner edits");
    assert!(updated.changed);
    assert_eq!(updated.plan.starts_at, new_start);
    assert_eq!(updated.plan.outing_budget_vnd, 800_000);
    let items = repo.items(plan.id).await.expect("items");
    let events: Vec<_> = items
        .iter()
        .map(|i| (i.seq, i.author_id, i.content.clone()))
        .collect();
    assert_eq!(
        events,
        vec![
            (
                1,
                Some(c.binh),
                ItemContent::System(SystemEvent::TimeChanged)
            ),
            (
                2,
                Some(c.binh),
                ItemContent::System(SystemEvent::BudgetChanged)
            ),
        ]
    );

    // Same values again: nothing changes, no new line.
    let same = repo
        .update(
            plan.id,
            c.an,
            &PlanChanges {
                starts_at: Some(new_start),
                outing_budget: None,
                partner_area: None,
            },
            now(),
        )
        .await
        .expect("no-op edit");
    assert!(!same.changed, "same values are not a change");
    assert_eq!(same.plan.starts_at, new_start);
    assert_eq!(repo.items(plan.id).await.expect("items").len(), 2);

    // A partner area is for surprise plans only.
    let err = repo
        .update(
            plan.id,
            c.an,
            &PlanChanges {
                starts_at: None,
                outing_budget: None,
                partner_area: Some(Areas::find("Quận 1")),
            },
            now(),
        )
        .await
        .expect_err("together has no partner area");
    assert!(matches!(err, DatePlanRepoError::WrongMode), "{err:?}");

    // Surprise: the area can be set and cleared; no chat lines.
    let surprise = repo
        .create(&new_plan(c.an, Mode::Surprise, Duration::days(3)), now())
        .await
        .expect("surprise");
    let set = repo
        .update(
            surprise.id,
            c.an,
            &PlanChanges {
                starts_at: Some(new_start),
                outing_budget: None,
                partner_area: Some(Areas::find("Gò Vấp")),
            },
            now(),
        )
        .await
        .expect("set area");
    assert!(set.changed);
    assert_eq!(set.plan.partner_area.as_deref(), Some("Gò Vấp"));
    let cleared = repo
        .update(
            surprise.id,
            c.an,
            &PlanChanges {
                starts_at: None,
                outing_budget: None,
                partner_area: Some(None),
            },
            now(),
        )
        .await
        .expect("clear area");
    assert!(cleared.changed);
    assert_eq!(cleared.plan.partner_area, None);
    assert!(repo.items(surprise.id).await.expect("items").is_empty());

    // Not visible: same answer as a missing plan.
    for (plan_id, user) in [(surprise.id, c.binh), (plan.id, c.stranger)] {
        let err = repo
            .update(plan_id, user, &PlanChanges::default(), now())
            .await
            .expect_err("not visible");
        assert!(matches!(err, DatePlanRepoError::NotFound), "{err:?}");
    }
}

#[sqlx::test]
async fn repo_cancel_cancels_pick_deletes_locations_and_is_idempotent(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let cafe = place(&pool, "Cà phê", false).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan");
    let item = repo
        .add_item(plan.id, c.an, &ItemContent::Place(cafe), now())
        .await
        .expect("card");
    repo.propose_pick(plan.id, c.an, item.id, now())
        .await
        .expect("pick");
    for who in [c.an, c.binh] {
        repo.upsert_location(
            plan.id,
            who,
            &PlanLocation::gps(point(10.77, 106.70)),
            now(),
        )
        .await
        .expect("location");
    }

    let err = repo
        .cancel(plan.id, c.stranger, now())
        .await
        .expect_err("stranger");
    assert!(matches!(err, DatePlanRepoError::NotFound), "{err:?}");

    assert_eq!(
        repo.cancel(plan.id, c.binh, now()).await.expect("cancel"),
        CancelOutcome::Cancelled
    );
    let (seen, _) = repo
        .get_for_viewer(plan.id, c.an)
        .await
        .expect("query")
        .expect("still visible as history");
    assert_eq!(seen.status, PlanStatus::Cancelled);
    assert_eq!(seen.cancel_reason, Some(CancelReason::ByUser));
    assert_eq!(pending_count(&pool, plan.id).await, 0);
    assert_eq!(repo.pending_pick(plan.id).await.expect("read"), None);
    assert_eq!(location_rows(&pool, plan.id).await, 0);
    let status =
        sqlx::query_scalar::<_, String>("SELECT status FROM date_plan_picks WHERE plan_id = $1")
            .bind(plan.id)
            .fetch_one(&pool)
            .await
            .expect("pick row");
    assert_eq!(status, "cancelled");

    assert_eq!(
        repo.cancel(plan.id, c.an, now()).await.expect("again"),
        CancelOutcome::AlreadyCancelled
    );

    // A plan that has started cannot be cancelled.
    let old = past_plan(&pool, &repo, c.an, Mode::Surprise).await;
    let err = repo.cancel(old, c.an, now()).await.expect_err("past");
    assert!(matches!(err, DatePlanRepoError::Closed), "{err:?}");
}

#[sqlx::test]
async fn repo_writes_on_past_cancelled_or_unlinked_plans_are_closed(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let cafe = place(&pool, "Cà phê", false).await;

    let past = past_plan(&pool, &repo, c.an, Mode::Together).await;
    let cancelled = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;
    repo.cancel(cancelled, c.an, now()).await.expect("cancel");
    // Still active, but its couple has ended (Task 8 will cancel such
    // plans inside the unlink).
    let orphan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;
    unlink(&pool, c.couple).await;

    for plan in [past, cancelled, orphan] {
        let results = [
            repo.update(plan, c.an, &PlanChanges::default(), now())
                .await
                .err(),
            repo.set_gift_budget(plan, c.an, Some(gift(1)), now())
                .await
                .err(),
            repo.upsert_location(plan, c.an, &PlanLocation::gps(point(10.77, 106.70)), now())
                .await
                .err(),
            repo.add_item(plan, c.an, &ItemContent::Place(cafe), now())
                .await
                .err(),
        ];
        for err in results {
            assert!(
                matches!(err, Some(DatePlanRepoError::Closed)),
                "plan {plan}: {err:?}"
            );
        }
    }
}

// ----------------------------------------------------------- gift budget

#[sqlx::test]
async fn repo_gift_budget_is_per_user(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan");

    repo.set_gift_budget(plan.id, c.an, Some(gift(4_444_444)), now())
        .await
        .expect("an sets");
    assert_eq!(
        repo.my_gift_budget(plan.id, c.binh).await.expect("read"),
        None
    );
    repo.set_gift_budget(plan.id, c.binh, Some(gift(200_000)), now())
        .await
        .expect("binh sets");
    repo.set_gift_budget(plan.id, c.an, Some(gift(0)), now())
        .await
        .expect("an overwrites");
    assert_eq!(
        repo.my_gift_budget(plan.id, c.an).await.expect("read"),
        Some(gift(0))
    );
    assert_eq!(
        repo.my_gift_budget(plan.id, c.binh).await.expect("read"),
        Some(gift(200_000))
    );

    repo.set_gift_budget(plan.id, c.binh, None, now())
        .await
        .expect("binh clears");
    assert_eq!(
        repo.my_gift_budget(plan.id, c.binh).await.expect("read"),
        None
    );
    assert_eq!(
        repo.my_gift_budget(plan.id, c.an).await.expect("read"),
        Some(gift(0))
    );

    // A stranger cannot write a budget on someone else's plan.
    let err = repo
        .set_gift_budget(plan.id, c.stranger, Some(gift(1)), now())
        .await
        .expect_err("stranger");
    assert!(matches!(err, DatePlanRepoError::NotFound), "{err:?}");
}

// --------------------------------------------------------------- location

#[sqlx::test]
async fn repo_location_upsert_keeps_one_row_per_user(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan");

    repo.upsert_location(
        plan.id,
        c.an,
        &PlanLocation::gps(point(10.7712, 106.7049)),
        now(),
    )
    .await
    .expect("first");
    let area = PlanLocation::area("Quận 7").expect("known area");
    repo.upsert_location(plan.id, c.an, &area, now() + Duration::minutes(5))
        .await
        .expect("second");
    repo.upsert_location(
        plan.id,
        c.binh,
        &PlanLocation::gps(point(10.80, 106.70)),
        now(),
    )
    .await
    .expect("partner");

    assert_eq!(location_rows(&pool, plan.id).await, 2);
    let mut locations = repo.locations(plan.id).await.expect("read");
    locations.sort_by_key(|l| l.user_id != c.an);
    assert_eq!(locations.len(), 2);
    assert_eq!(locations[0].user_id, c.an);
    assert_eq!(locations[0].location, area);
    assert_eq!(locations[1].user_id, c.binh);
    // GPS points are stored rounded to two decimals (P33).
    let stored = sqlx::query_as::<_, (f64, f64, String)>(
        "SELECT lat, lng, source FROM date_plan_locations WHERE plan_id = $1 AND user_id = $2",
    )
    .bind(plan.id)
    .bind(c.binh)
    .fetch_one(&pool)
    .await
    .expect("row");
    assert_eq!(stored, (10.80, 106.70, "gps".to_owned()));
}

#[sqlx::test]
async fn repo_delete_stale_locations_removes_only_past_and_cancelled(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let spot = PlanLocation::gps(point(10.77, 106.70));

    let upcoming = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("upcoming")
        .id;
    let cancelled = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("cancelled")
        .id;
    let past = repo
        .create(&new_plan(c.an, Mode::Surprise, Duration::hours(2)), now())
        .await
        .expect("soon past")
        .id;
    for plan in [upcoming, cancelled, past] {
        for who in [c.an, c.binh] {
            if plan == past && who == c.binh {
                continue;
            }
            repo.upsert_location(plan, who, &spot, now())
                .await
                .expect("location");
        }
    }
    // Rows written directly, as a cancel by unlink would leave none: this
    // checks the sweep itself.
    sqlx::query("UPDATE date_plans SET status = 'cancelled', cancel_reason = 'by_user', cancelled_at = $2 WHERE id = $1")
        .bind(cancelled)
        .bind(now())
        .execute(&pool)
        .await
        .expect("cancel without cleaning");

    let deleted = repo
        .delete_stale_locations(now() + Duration::hours(2))
        .await
        .expect("sweep");
    assert_eq!(deleted, 3);
    assert_eq!(location_rows(&pool, upcoming).await, 2);
    assert_eq!(location_rows(&pool, cancelled).await, 0);
    assert_eq!(location_rows(&pool, past).await, 0);
    assert_eq!(
        repo.delete_stale_locations(now() + Duration::hours(2))
            .await
            .expect("sweep again"),
        0
    );
}

// ------------------------------------------------------------------ chat

#[sqlx::test]
async fn repo_seq_increments_per_plan(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let cafe = place(&pool, "Cà phê", false).await;
    let first = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;
    let second = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(4)), now())
        .await
        .expect("plan")
        .id;

    let custom = CustomPlace::parse(" Quán\n nhà  bà Tư ", "12 Lê Lợi").expect("custom");
    let contents = [
        ItemContent::Place(cafe),
        ItemContent::Custom(custom.clone()),
        ItemContent::QuickReply(QuickReply::TooFar),
    ];
    for (n, content) in contents.iter().enumerate() {
        let author = if n % 2 == 0 { c.an } else { c.binh };
        let item = repo
            .add_item(first, author, content, now())
            .await
            .expect("add");
        assert_eq!(item.seq, n as i32 + 1);
        assert_eq!(item.author_id, Some(author));
    }
    let other = repo
        .add_item(
            second,
            c.binh,
            &ItemContent::QuickReply(QuickReply::LooksGood),
            now(),
        )
        .await
        .expect("add to other plan");
    assert_eq!(other.seq, 1);

    let items = repo.items(first).await.expect("items");
    assert_eq!(
        items.iter().map(|i| i.seq).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    assert_eq!(items[1].content, ItemContent::Custom(custom));
    if let ItemContent::Custom(stored) = &items[1].content {
        assert_eq!(stored.name(), "Quán nhà bà Tư");
    }

    // Concurrent adds wait on the plan's row lock: distinct numbers, no
    // unique violation.
    let (pricey, next_time, card) = (
        ItemContent::QuickReply(QuickReply::TooPricey),
        ItemContent::QuickReply(QuickReply::NextTime),
        ItemContent::Place(cafe),
    );
    let (a, b, d) = tokio::join!(
        repo.add_item(second, c.an, &pricey, now()),
        repo.add_item(second, c.binh, &next_time, now()),
        repo.add_item(second, c.an, &card, now()),
    );
    let mut seqs = vec![a.expect("a").seq, b.expect("b").seq, d.expect("d").seq];
    seqs.sort_unstable();
    assert_eq!(seqs, vec![2, 3, 4]);
}

#[sqlx::test]
async fn repo_add_item_checks_mode_place_and_cap(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let hidden = place(&pool, "Quán ẩn", true).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;

    for content in [
        ItemContent::Place(hidden),
        ItemContent::Place(Uuid::new_v4()),
    ] {
        let err = repo
            .add_item(plan, c.an, &content, now())
            .await
            .expect_err("unavailable place");
        assert!(
            matches!(err, DatePlanRepoError::PlaceUnavailable),
            "{err:?}"
        );
    }

    let surprise = repo
        .create(&new_plan(c.an, Mode::Surprise, Duration::days(3)), now())
        .await
        .expect("surprise")
        .id;
    let err = repo
        .add_item(
            surprise,
            c.an,
            &ItemContent::QuickReply(QuickReply::TooFar),
            now(),
        )
        .await
        .expect_err("surprise has no chat");
    assert!(matches!(err, DatePlanRepoError::WrongMode), "{err:?}");

    // Fill the plan up to the cap directly, then one more is refused.
    sqlx::query(
        r#"INSERT INTO date_plan_items (plan_id, seq, kind, author_id, quick_code, created_at)
           SELECT $1, n, 'quick_reply', $2, 'too_far', $3 FROM generate_series(1, $4) AS n"#,
    )
    .bind(plan)
    .bind(c.an)
    .bind(now())
    .bind(MAX_ITEMS_PER_PLAN as i32)
    .execute(&pool)
    .await
    .expect("fill");
    let err = repo
        .add_item(
            plan,
            c.binh,
            &ItemContent::QuickReply(QuickReply::LetMeLook),
            now(),
        )
        .await
        .expect_err("cap");
    assert!(matches!(err, DatePlanRepoError::LimitReached), "{err:?}");
}

// ----------------------------------------------------------------- picks

#[sqlx::test]
async fn repo_second_pending_pick_violates_unique_index(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let cafe = place(&pool, "Cà phê", false).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;
    let one = repo
        .add_item(plan, c.an, &ItemContent::Place(cafe), now())
        .await
        .expect("card");
    let two = repo
        .add_item(
            plan,
            c.binh,
            &ItemContent::Custom(CustomPlace::parse("Nhà", "1 A").expect("ok")),
            now(),
        )
        .await
        .expect("card");

    let pick = repo
        .propose_pick(plan, c.an, one.id, now())
        .await
        .expect("first pick");
    assert_eq!(pick.status, PickStatus::Pending);
    assert_eq!(pick.proposer_id, c.an);
    assert_eq!(repo.pending_pick(plan).await.expect("read"), Some(pick));

    let err = repo
        .propose_pick(plan, c.binh, two.id, now())
        .await
        .expect_err("second pick");
    assert!(matches!(err, DatePlanRepoError::PickPending), "{err:?}");

    // The index itself refuses a second pending row, whatever the code does.
    let raw = sqlx::query(
        "INSERT INTO date_plan_picks (plan_id, item_id, proposer_id, status, created_at)
         VALUES ($1, $2, $3, 'pending', $4)",
    )
    .bind(plan)
    .bind(two.id)
    .bind(c.binh)
    .bind(now())
    .execute(&pool)
    .await
    .expect_err("unique index");
    let constraint = raw
        .as_database_error()
        .and_then(|db| db.constraint())
        .map(str::to_owned);
    assert_eq!(constraint.as_deref(), Some("uq_date_plan_picks_pending"));
    assert_eq!(pending_count(&pool, plan).await, 1);
}

#[sqlx::test]
async fn repo_concurrent_picks_leave_exactly_one_pending(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let cafe = place(&pool, "Cà phê", false).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;
    let one = repo
        .add_item(plan, c.an, &ItemContent::Place(cafe), now())
        .await
        .expect("card");
    let two = repo
        .add_item(plan, c.binh, &ItemContent::Place(cafe), now())
        .await
        .expect("card");

    let (a, b) = tokio::join!(
        repo.propose_pick(plan, c.an, one.id, now()),
        repo.propose_pick(plan, c.binh, two.id, now()),
    );
    let outcomes = [a.is_ok(), b.is_ok()];
    assert_eq!(outcomes.iter().filter(|ok| **ok).count(), 1, "{outcomes:?}");
    for err in [a.err(), b.err()].into_iter().flatten() {
        assert!(matches!(err, DatePlanRepoError::PickPending), "{err:?}");
    }
    assert_eq!(pending_count(&pool, plan).await, 1);
}

#[sqlx::test]
async fn repo_propose_only_accepts_place_items_of_the_same_plan(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let cafe = place(&pool, "Cà phê", false).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;
    let other = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(4)), now())
        .await
        .expect("plan")
        .id;
    let reply = repo
        .add_item(
            plan,
            c.an,
            &ItemContent::QuickReply(QuickReply::SomewhereElse),
            now(),
        )
        .await
        .expect("reply");
    let foreign = repo
        .add_item(other, c.an, &ItemContent::Place(cafe), now())
        .await
        .expect("card of the other plan");

    for item in [reply.id, foreign.id, Uuid::new_v4()] {
        let err = repo
            .propose_pick(plan, c.binh, item, now())
            .await
            .expect_err("not pickable");
        assert!(matches!(err, DatePlanRepoError::ItemNotPickable), "{err:?}");
    }

    // A card whose place was hidden afterwards cannot be picked.
    let card = repo
        .add_item(plan, c.an, &ItemContent::Place(cafe), now())
        .await
        .expect("card");
    sqlx::query("UPDATE places SET hidden_at = now() WHERE id = $1")
        .bind(cafe)
        .execute(&pool)
        .await
        .expect("hide");
    let err = repo
        .propose_pick(plan, c.binh, card.id, now())
        .await
        .expect_err("hidden");
    assert!(
        matches!(err, DatePlanRepoError::PlaceUnavailable),
        "{err:?}"
    );

    // The composite key keeps a pick inside its own plan, whatever the code
    // does.
    let raw = sqlx::query(
        "INSERT INTO date_plan_picks (plan_id, item_id, proposer_id, status, created_at)
         VALUES ($1, $2, $3, 'pending', $4)",
    )
    .bind(plan)
    .bind(foreign.id)
    .bind(c.an)
    .bind(now())
    .execute(&pool)
    .await;
    assert!(raw.is_err(), "pick of another plan's item was stored");
}

#[sqlx::test]
async fn repo_respond_accept_and_decline(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let cafe = place(&pool, "Cà phê", false).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;
    let first = repo
        .add_item(plan, c.an, &ItemContent::Place(cafe), now())
        .await
        .expect("card");
    let pick = repo
        .propose_pick(plan, c.an, first.id, now())
        .await
        .expect("pick");

    let err = repo
        .respond_pick(plan, c.an, pick.id, true, now())
        .await
        .expect_err("proposer");
    assert!(matches!(err, DatePlanRepoError::NotYourTurn), "{err:?}");
    let err = repo
        .respond_pick(plan, c.stranger, pick.id, true, now())
        .await
        .expect_err("stranger");
    assert!(matches!(err, DatePlanRepoError::NotFound), "{err:?}");

    let accepted = repo
        .respond_pick(plan, c.binh, pick.id, true, now())
        .await
        .expect("accept");
    assert_eq!(accepted.status, PickStatus::Accepted);
    assert_eq!(accepted.resolved_at, Some(now()));
    let (seen, _) = repo
        .get_for_viewer(plan, c.an)
        .await
        .expect("query")
        .expect("visible");
    assert_eq!(seen.confirmed_item_id, Some(first.id));
    let last = repo.items(plan).await.expect("items").pop().expect("item");
    assert_eq!(last.content, ItemContent::System(SystemEvent::Confirmed));
    assert_eq!(last.author_id, Some(c.binh));

    // Answering again: no longer pending.
    let err = repo
        .respond_pick(plan, c.binh, pick.id, true, now())
        .await
        .expect_err("resolved");
    assert!(matches!(err, DatePlanRepoError::PickNotPending), "{err:?}");

    // "Chọn lại": a declined new round keeps the earlier confirmation.
    let second = repo
        .add_item(plan, c.binh, &ItemContent::Place(cafe), now())
        .await
        .expect("card");
    let again = repo
        .propose_pick(plan, c.binh, second.id, now())
        .await
        .expect("new round");
    let declined = repo
        .respond_pick(plan, c.an, again.id, false, now())
        .await
        .expect("decline");
    assert_eq!(declined.status, PickStatus::Declined);
    let (seen, _) = repo
        .get_for_viewer(plan, c.binh)
        .await
        .expect("query")
        .expect("visible");
    assert_eq!(seen.confirmed_item_id, Some(first.id));
    let last = repo.items(plan).await.expect("items").pop().expect("item");
    assert_eq!(last.content, ItemContent::System(SystemEvent::PickDeclined));
    assert_eq!(last.author_id, Some(c.an));
    assert_eq!(repo.pending_pick(plan).await.expect("read"), None);
}

#[sqlx::test]
async fn repo_withdraw_only_by_proposer_and_idempotent(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let cafe = place(&pool, "Cà phê", false).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;
    let card = repo
        .add_item(plan, c.an, &ItemContent::Place(cafe), now())
        .await
        .expect("card");
    let pick = repo
        .propose_pick(plan, c.an, card.id, now())
        .await
        .expect("pick");

    let err = repo
        .withdraw_pick(plan, c.binh, pick.id, now())
        .await
        .expect_err("partner");
    assert!(matches!(err, DatePlanRepoError::NotYourTurn), "{err:?}");

    let withdrawn = repo
        .withdraw_pick(plan, c.an, pick.id, now())
        .await
        .expect("withdraw")
        .expect("was pending");
    assert_eq!(withdrawn.status, PickStatus::Withdrawn);
    let last = repo.items(plan).await.expect("items").pop().expect("item");
    assert_eq!(
        last.content,
        ItemContent::System(SystemEvent::PickWithdrawn)
    );
    assert_eq!(last.author_id, Some(c.an));

    assert_eq!(
        repo.withdraw_pick(plan, c.an, pick.id, now())
            .await
            .expect("again"),
        None
    );
    assert_eq!(
        repo.withdraw_pick(plan, c.an, Uuid::new_v4(), now())
            .await
            .expect("unknown"),
        None
    );
}

#[sqlx::test]
async fn repo_confirm_surprise_adds_card_and_confirms(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let cafe = place(&pool, "Cà phê", false).await;
    let hidden = place(&pool, "Quán ẩn", true).await;
    let surprise = repo
        .create(&new_plan(c.an, Mode::Surprise, Duration::days(3)), now())
        .await
        .expect("surprise")
        .id;

    let err = repo
        .confirm_surprise(surprise, c.binh, &ItemContent::Place(cafe), now())
        .await
        .expect_err("partner cannot see it");
    assert!(matches!(err, DatePlanRepoError::NotFound), "{err:?}");
    let err = repo
        .confirm_surprise(surprise, c.an, &ItemContent::Place(hidden), now())
        .await
        .expect_err("hidden");
    assert!(
        matches!(err, DatePlanRepoError::PlaceUnavailable),
        "{err:?}"
    );
    let err = repo
        .confirm_surprise(
            surprise,
            c.an,
            &ItemContent::QuickReply(QuickReply::TooFar),
            now(),
        )
        .await
        .expect_err("not a place");
    assert!(matches!(err, DatePlanRepoError::InvalidContent), "{err:?}");

    let confirmed = repo
        .confirm_surprise(surprise, c.an, &ItemContent::Place(cafe), now())
        .await
        .expect("confirm");
    let items = repo.items(surprise).await.expect("items");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].content, ItemContent::Place(cafe));
    assert_eq!(confirmed.confirmed_item_id, Some(items[0].id));

    // Confirming again replaces the choice.
    let custom = CustomPlace::parse("Nhà hàng", "9 Đồng Khởi").expect("custom");
    let again = repo
        .confirm_surprise(surprise, c.an, &ItemContent::Custom(custom), now())
        .await
        .expect("confirm again");
    let items = repo.items(surprise).await.expect("items");
    assert_eq!(items.len(), 2);
    assert_eq!(again.confirmed_item_id, Some(items[1].id));

    let together = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("together")
        .id;
    let err = repo
        .confirm_surprise(together, c.an, &ItemContent::Place(cafe), now())
        .await
        .expect_err("together uses picks");
    assert!(matches!(err, DatePlanRepoError::WrongMode), "{err:?}");
}

// ------------------------------------------------- review follow-ups

#[sqlx::test]
async fn repo_list_returns_the_confirmed_place_without_place_names(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let cafe = place(&pool, "Cà phê", false).await;

    let together = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(1)), now())
        .await
        .expect("together")
        .id;
    let card = repo
        .add_item(together, c.an, &ItemContent::Place(cafe), now())
        .await
        .expect("card");
    let pick = repo
        .propose_pick(together, c.an, card.id, now())
        .await
        .expect("pick");
    repo.respond_pick(together, c.binh, pick.id, true, now())
        .await
        .expect("accept");

    let surprise = repo
        .create(&new_plan(c.an, Mode::Surprise, Duration::days(2)), now())
        .await
        .expect("surprise")
        .id;
    let custom = CustomPlace::parse("Nhà hàng Bí Mật", "9 Đồng Khởi").expect("custom");
    repo.confirm_surprise(surprise, c.an, &ItemContent::Custom(custom), now())
        .await
        .expect("confirm");

    let open = repo
        .create(&new_plan(c.binh, Mode::Together, Duration::days(3)), now())
        .await
        .expect("open")
        .id;

    let (entries, _) = repo
        .list_for_user(c.an, ListScope::Upcoming, now(), first_page())
        .await
        .expect("list");
    let confirmed: Vec<_> = entries
        .iter()
        .map(|e| (e.plan.id, e.confirmed.clone()))
        .collect();
    assert_eq!(
        confirmed,
        vec![
            (together, Some(ConfirmedPlace::Catalogue(cafe))),
            (
                surprise,
                Some(ConfirmedPlace::Custom("Nhà hàng Bí Mật".to_owned()))
            ),
            (open, None),
        ]
    );
    let (entries, _) = repo
        .list_for_user(c.binh, ListScope::Upcoming, now(), first_page())
        .await
        .expect("list");
    let confirmed: Vec<_> = entries
        .iter()
        .map(|e| (e.plan.id, e.confirmed.clone()))
        .collect();
    assert_eq!(
        confirmed,
        vec![
            (together, Some(ConfirmedPlace::Catalogue(cafe))),
            (open, None)
        ]
    );
}

#[sqlx::test]
async fn repo_location_flags_say_only_who_has_a_location(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;
    let other = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(4)), now())
        .await
        .expect("other plan")
        .id;
    let spot = PlanLocation::gps(point(10.77, 106.70));
    let flags = |mine, partner| LocationFlags { mine, partner };

    assert_eq!(
        repo.location_flags(plan, c.an).await.expect("flags"),
        flags(false, false)
    );
    // Another plan's location does not count.
    repo.upsert_location(other, c.binh, &spot, now())
        .await
        .expect("other");
    repo.upsert_location(plan, c.an, &spot, now())
        .await
        .expect("an");
    assert_eq!(
        repo.location_flags(plan, c.an).await.expect("flags"),
        flags(true, false)
    );
    assert_eq!(
        repo.location_flags(plan, c.binh).await.expect("flags"),
        flags(false, true)
    );
    repo.upsert_location(plan, c.binh, &spot, now())
        .await
        .expect("binh");
    assert_eq!(
        repo.location_flags(plan, c.an).await.expect("flags"),
        flags(true, true)
    );
}

#[sqlx::test]
async fn repo_gps_location_is_stored_rounded(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;
    // The only public way to build a GPS location.
    repo.upsert_location(
        plan,
        c.an,
        &PlanLocation::gps(point(10.77649, 106.70351)),
        now(),
    )
    .await
    .expect("store");
    let stored = sqlx::query_as::<_, (f64, f64)>(
        "SELECT lat, lng FROM date_plan_locations WHERE plan_id = $1 AND user_id = $2",
    )
    .bind(plan)
    .bind(c.an)
    .fetch_one(&pool)
    .await
    .expect("row");
    assert_eq!(stored, (10.78, 106.70));
}

/// Every pick path on a together plan whose couple has unlinked. Task 8
/// will cancel such plans inside the unlink; until then they answer
/// `Closed`, `cancel` included (the plan is not cancelled again by a user).
#[sqlx::test]
async fn repo_pick_paths_and_partner_writes_are_closed_after_unlink(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let cafe = place(&pool, "Cà phê", false).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;
    let first = repo
        .add_item(plan, c.an, &ItemContent::Place(cafe), now())
        .await
        .expect("card");
    let second = repo
        .add_item(plan, c.binh, &ItemContent::Place(cafe), now())
        .await
        .expect("card");
    let pick = repo
        .propose_pick(plan, c.an, first.id, now())
        .await
        .expect("pick before unlink");
    unlink(&pool, c.couple).await;

    let spot = PlanLocation::gps(point(10.77, 106.70));
    let place_card = ItemContent::Place(cafe);
    for who in [c.an, c.binh] {
        let results = [
            repo.propose_pick(plan, who, second.id, now()).await.err(),
            repo.respond_pick(plan, who, pick.id, true, now())
                .await
                .err(),
            repo.respond_pick(plan, who, pick.id, false, now())
                .await
                .err(),
            repo.withdraw_pick(plan, who, pick.id, now()).await.err(),
            repo.add_item(plan, who, &place_card, now()).await.err(),
            repo.update(plan, who, &PlanChanges::default(), now())
                .await
                .err(),
            repo.set_gift_budget(plan, who, Some(gift(1)), now())
                .await
                .err(),
            repo.upsert_location(plan, who, &spot, now()).await.err(),
            repo.cancel(plan, who, now()).await.err(),
        ];
        for (n, err) in results.into_iter().enumerate() {
            assert!(
                matches!(err, Some(DatePlanRepoError::Closed)),
                "user {who}, call {n}: {err:?}"
            );
        }
    }
    // Nothing changed.
    assert_eq!(pending_count(&pool, plan).await, 1);
    let (seen, _) = repo
        .get_for_viewer(plan, c.binh)
        .await
        .expect("query")
        .expect("history stays visible");
    assert_eq!(seen.status, PlanStatus::Active);
    assert_eq!(seen.confirmed_item_id, None);
}

#[sqlx::test]
async fn repo_pick_paths_are_closed_on_past_and_cancelled_plans(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let cafe = place(&pool, "Cà phê", false).await;
    let place_card = ItemContent::Place(cafe);

    // (plan, pick, second card) on an upcoming together plan.
    let mut setups = Vec::new();
    for _ in 0..2 {
        let plan = repo
            .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
            .await
            .expect("plan")
            .id;
        let first = repo
            .add_item(plan, c.an, &place_card, now())
            .await
            .expect("card");
        let second = repo
            .add_item(plan, c.binh, &place_card, now())
            .await
            .expect("card");
        let pick = repo
            .propose_pick(plan, c.an, first.id, now())
            .await
            .expect("pick");
        setups.push((plan, pick.id, second.id));
    }
    let (past, cancelled) = (setups[0], setups[1]);
    sqlx::query("UPDATE date_plans SET starts_at = $2 WHERE id = $1")
        .bind(past.0)
        .bind(now() - Duration::hours(1))
        .execute(&pool)
        .await
        .expect("move into the past");
    repo.cancel(cancelled.0, c.an, now()).await.expect("cancel");

    for (plan, pick, card) in [past, cancelled] {
        let results = [
            repo.propose_pick(plan, c.binh, card, now()).await.err(),
            repo.respond_pick(plan, c.binh, pick, true, now())
                .await
                .err(),
            repo.respond_pick(plan, c.binh, pick, false, now())
                .await
                .err(),
            repo.withdraw_pick(plan, c.an, pick, now()).await.err(),
        ];
        for (n, err) in results.into_iter().enumerate() {
            assert!(
                matches!(err, Some(DatePlanRepoError::Closed)),
                "plan {plan}, call {n}: {err:?}"
            );
        }
    }

    let past_surprise = past_plan(&pool, &repo, c.an, Mode::Surprise).await;
    let cancelled_surprise = repo
        .create(&new_plan(c.an, Mode::Surprise, Duration::days(3)), now())
        .await
        .expect("surprise")
        .id;
    repo.cancel(cancelled_surprise, c.an, now())
        .await
        .expect("cancel");
    for plan in [past_surprise, cancelled_surprise] {
        let err = repo
            .confirm_surprise(plan, c.an, &place_card, now())
            .await
            .expect_err("closed");
        assert!(matches!(err, DatePlanRepoError::Closed), "{err:?}");
    }
}

// ------------------------------------------- system lines (DECISIONS #41)

#[sqlx::test]
async fn repo_repeated_system_line_by_same_author_is_merged(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;

    // Bình changes the time five times in a row: one line, with the time
    // of the last change.
    for n in 1..=5 {
        let changes = PlanChanges {
            starts_at: Some(now() + Duration::days(3) + Duration::hours(n)),
            ..PlanChanges::default()
        };
        let later = now() + Duration::minutes(n);
        let outcome = repo
            .update(plan, c.binh, &changes, later)
            .await
            .expect("edit");
        assert!(outcome.changed);
    }
    let items = repo.items(plan).await.expect("items");
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0].seq, 1);
    assert_eq!(items[0].author_id, Some(c.binh));
    assert_eq!(
        items[0].content,
        ItemContent::System(SystemEvent::TimeChanged)
    );
    assert_eq!(items[0].created_at, now() + Duration::minutes(5));
}

#[sqlx::test]
async fn repo_system_lines_merge_across_partners_within_the_trailing_run(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;
    let time = |hours: i64| PlanChanges {
        starts_at: Some(now() + Duration::days(3) + Duration::hours(hours)),
        ..PlanChanges::default()
    };
    let budget = |vnd: i64| PlanChanges {
        outing_budget: Some(outing(vnd)),
        ..PlanChanges::default()
    };

    repo.update(plan, c.binh, &time(1), now())
        .await
        .expect("Bình");
    // The other partner, same code: merged, and the line is now An's.
    repo.update(plan, c.an, &time(2), now() + Duration::minutes(1))
        .await
        .expect("An");
    let after_an = repo.items(plan).await.expect("items");
    assert_eq!(after_an.len(), 1, "{after_an:?}");
    assert_eq!(after_an[0].author_id, Some(c.an), "the line is now An's");
    // Another code: a new line.
    repo.update(plan, c.an, &budget(700_000), now())
        .await
        .expect("An budget");
    // Same code inside the trailing run (seq 1-2): merged into seq 1.
    repo.update(plan, c.binh, &time(3), now() + Duration::minutes(2))
        .await
        .expect("Bình again");
    // A user line ends the run.
    repo.add_item(
        plan,
        c.binh,
        &ItemContent::QuickReply(QuickReply::LetMeLook),
        now(),
    )
    .await
    .expect("quick reply");
    repo.update(plan, c.an, &time(4), now())
        .await
        .expect("An after a reply");

    let lines: Vec<_> = repo
        .items(plan)
        .await
        .expect("items")
        .into_iter()
        .map(|i| (i.seq, i.author_id, i.content))
        .collect();
    assert_eq!(
        lines,
        vec![
            (
                1,
                Some(c.binh),
                ItemContent::System(SystemEvent::TimeChanged)
            ),
            (
                2,
                Some(c.an),
                ItemContent::System(SystemEvent::BudgetChanged)
            ),
            (
                3,
                Some(c.binh),
                ItemContent::QuickReply(QuickReply::LetMeLook)
            ),
            (4, Some(c.an), ItemContent::System(SystemEvent::TimeChanged)),
        ]
    );
    let first = &repo.items(plan).await.expect("items")[0];
    assert_eq!(first.created_at, now() + Duration::minutes(2));
}

#[sqlx::test]
async fn repo_partners_taking_turns_keep_one_line(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;

    // An, Bình, An, ... change the time 20 times (code review #2).
    for n in 1..=20 {
        let who = if n % 2 == 0 { c.binh } else { c.an };
        let changes = PlanChanges {
            starts_at: Some(now() + Duration::days(3) + Duration::hours(n)),
            ..PlanChanges::default()
        };
        repo.update(plan, who, &changes, now() + Duration::minutes(n))
            .await
            .expect("edit");
    }
    let items = repo.items(plan).await.expect("items");
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(
        items[0].author_id,
        Some(c.binh),
        "the last one to change it"
    );
    assert_eq!(items[0].created_at, now() + Duration::minutes(20));
}

#[sqlx::test]
async fn repo_pick_answers_merge_only_with_the_same_author(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let cafe = place(&pool, "Cà phê", false).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;
    let card = repo
        .add_item(plan, c.an, &ItemContent::Place(cafe), now())
        .await
        .expect("card")
        .id;
    let decline = |proposer: Uuid, answerer: Uuid| {
        let repo = &repo;
        async move {
            let pick = repo
                .propose_pick(plan, proposer, card, now())
                .await
                .expect("pick");
            repo.respond_pick(plan, answerer, pick.id, false, now())
                .await
                .expect("decline");
        }
    };

    // Bình declines An's proposal, then An declines Bình's: two lines, each
    // keeps the partner who answered.
    decline(c.an, c.binh).await;
    decline(c.binh, c.an).await;
    // Bình declines again: merged into Bình's own line.
    decline(c.an, c.binh).await;

    let lines: Vec<_> = repo
        .items(plan)
        .await
        .expect("items")
        .into_iter()
        .map(|i| (i.author_id, i.content))
        .collect();
    assert_eq!(
        lines,
        vec![
            (Some(c.an), ItemContent::Place(cafe)),
            (Some(c.binh), ItemContent::System(SystemEvent::PickDeclined)),
            (Some(c.an), ItemContent::System(SystemEvent::PickDeclined)),
        ]
    );
}

#[sqlx::test]
async fn repo_a_confirmed_line_ends_the_run(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let cafe = place(&pool, "Cà phê", false).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;
    let card = repo
        .add_item(plan, c.an, &ItemContent::Place(cafe), now())
        .await
        .expect("card");
    let time = |hours: i64| PlanChanges {
        starts_at: Some(now() + Duration::days(3) + Duration::hours(hours)),
        ..PlanChanges::default()
    };
    repo.update(plan, c.an, &time(1), now())
        .await
        .expect("time");
    let pick = repo
        .propose_pick(plan, c.an, card.id, now())
        .await
        .expect("pick");
    repo.respond_pick(plan, c.binh, pick.id, true, now())
        .await
        .expect("accept");
    // After "Chốt kèo!", a time change is a new line, not merged above it.
    repo.update(plan, c.binh, &time(2), now())
        .await
        .expect("time");

    let codes: Vec<_> = repo
        .items(plan)
        .await
        .expect("items")
        .into_iter()
        .map(|i| i.content)
        .collect();
    assert_eq!(
        codes,
        vec![
            ItemContent::Place(cafe),
            ItemContent::System(SystemEvent::TimeChanged),
            ItemContent::System(SystemEvent::Confirmed),
            ItemContent::System(SystemEvent::TimeChanged),
        ]
    );
}

#[sqlx::test]
async fn repo_edits_of_time_and_budget_together_stay_at_two_lines(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;

    // Bình changes both fields in one PATCH, ten times (code review #1).
    for n in 1..=10 {
        let changes = PlanChanges {
            starts_at: Some(now() + Duration::days(3) + Duration::hours(n)),
            outing_budget: Some(outing(500_000 + n * 10_000)),
            ..PlanChanges::default()
        };
        let outcome = repo
            .update(plan, c.binh, &changes, now() + Duration::minutes(n))
            .await
            .expect("edit");
        assert!(outcome.changed);
    }
    let lines: Vec<_> = repo
        .items(plan)
        .await
        .expect("items")
        .into_iter()
        .map(|i| (i.seq, i.author_id, i.content, i.created_at))
        .collect();
    let last = now() + Duration::minutes(10);
    assert_eq!(
        lines,
        vec![
            (
                1,
                Some(c.binh),
                ItemContent::System(SystemEvent::TimeChanged),
                last
            ),
            (
                2,
                Some(c.binh),
                ItemContent::System(SystemEvent::BudgetChanged),
                last
            ),
        ]
    );
}

#[sqlx::test]
async fn repo_confirmed_lines_are_never_merged(pool: PgPool) {
    let repo = PgDatePlanRepository::new(pool.clone());
    let c = couple(&pool).await;
    let cafe = place(&pool, "Cà phê", false).await;
    let plan = repo
        .create(&new_plan(c.an, Mode::Together, Duration::days(3)), now())
        .await
        .expect("plan")
        .id;
    let card = repo
        .add_item(plan, c.an, &ItemContent::Place(cafe), now())
        .await
        .expect("card");
    for _ in 0..2 {
        let pick = repo
            .propose_pick(plan, c.an, card.id, now())
            .await
            .expect("pick");
        repo.respond_pick(plan, c.binh, pick.id, true, now())
            .await
            .expect("accept");
    }
    let confirmed = repo
        .items(plan)
        .await
        .expect("items")
        .into_iter()
        .filter(|i| i.content == ItemContent::System(SystemEvent::Confirmed))
        .count();
    assert_eq!(confirmed, 2, "each \"Chốt kèo!\" stays visible");
}

// ================================================================== API
//
// The API tests run on the real router with the `TestApp` clock, which
// starts at 2026-11-25T09:00:00Z.

const PASSWORD: &str = "correct horse battery";
/// An's gift budget in the privacy tests: an odd number that no other value
/// in a response can contain by accident.
const AN_GIFT: i64 = 4_444_444;

/// A start time `days` after the `TestApp` clock's start, as RFC 3339.
fn api_start(days: i64) -> String {
    (default_start() + Duration::days(days)).to_rfc3339()
}

struct ApiUser {
    id: Uuid,
    token: String,
}

async fn api_user(app: &TestApp, email: &str) -> ApiUser {
    let res = app.register(email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    let token = res.body["access_token"]
        .as_str()
        .expect("access_token is a string")
        .to_owned();
    let me = app.get("/api/v1/me").bearer(&token).send().await;
    assert_eq!(me.status, StatusCode::OK, "{}", me.text);
    let id = me.body["id"]
        .as_str()
        .expect("id is a string")
        .parse()
        .expect("id is a UUID");
    ApiUser { id, token }
}

/// A fresh access token, for tests that move the clock past the 15-minute
/// lifetime of the first one.
async fn sign_in(app: &TestApp, email: &str) -> String {
    let res = app
        .post("/api/v1/auth/login")
        .json(&json!({ "email": email, "password": PASSWORD }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res.body["access_token"]
        .as_str()
        .expect("access_token is a string")
        .to_owned()
}

/// An and Bình linked through the API, Chi alone.
struct ApiCouple {
    app: TestApp,
    an: ApiUser,
    binh: ApiUser,
    chi: ApiUser,
}

async fn api_couple(pool: PgPool) -> ApiCouple {
    let app = TestApp::new(pool);
    let an = api_user(&app, "an@example.com").await;
    let binh = api_user(&app, "binh@example.com").await;
    let chi = api_user(&app, "chi@example.com").await;
    app.link(&an.token, &binh.token).await;
    ApiCouple { app, an, binh, chi }
}

async fn create_plan(app: &TestApp, token: &str, body: Value) -> TestResponse {
    app.post("/api/v1/date-plans")
        .bearer(token)
        .json(&body)
        .send()
        .await
}

/// Creates a plan and returns its id; panics unless the answer is 201.
async fn plan_id(app: &TestApp, token: &str, body: Value) -> String {
    let res = create_plan(app, token, body).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["id"].as_str().expect("id").to_owned()
}

fn together(days: i64) -> Value {
    json!({ "mode": "together", "starts_at": api_start(days), "outing_budget_vnd": 500000 })
}

fn surprise(days: i64) -> Value {
    json!({ "mode": "surprise", "starts_at": api_start(days), "outing_budget_vnd": 500000 })
}

async fn get_plan(app: &TestApp, token: &str, id: &str) -> TestResponse {
    app.get(&format!("/api/v1/date-plans/{id}"))
        .bearer(token)
        .send()
        .await
}

async fn delete_plan(app: &TestApp, token: &str, id: &str) -> TestResponse {
    app.delete(&format!("/api/v1/date-plans/{id}"))
        .bearer(token)
        .send()
        .await
}

async fn patch_plan(app: &TestApp, token: &str, id: &str, body: Value) -> TestResponse {
    app.patch(&format!("/api/v1/date-plans/{id}"))
        .bearer(token)
        .json(&body)
        .send()
        .await
}

async fn put_location(app: &TestApp, token: &str, id: &str, body: Value) -> TestResponse {
    app.put(&format!("/api/v1/date-plans/{id}/my-location"))
        .bearer(token)
        .json(&body)
        .send()
        .await
}

async fn put_gift(app: &TestApp, token: &str, id: &str, amount: Value) -> TestResponse {
    app.put(&format!("/api/v1/date-plans/{id}/my-gift-budget"))
        .bearer(token)
        .json(&json!({ "amount_vnd": amount }))
        .send()
        .await
}

async fn list_plans(app: &TestApp, token: &str, query: &str) -> TestResponse {
    app.get(&format!("/api/v1/date-plans{query}"))
        .bearer(token)
        .send()
        .await
}

fn ids_of(list: &TestResponse) -> Vec<String> {
    list.body["items"]
        .as_array()
        .unwrap_or_else(|| panic!("no items: {}", list.text))
        .iter()
        .map(|item| item["id"].as_str().expect("id").to_owned())
        .collect()
}

fn field_codes(res: &TestResponse, field: &str) -> Value {
    res.body["error"]["fields"][field].clone()
}

/// Every key anywhere in `value`.
fn keys(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                out.push(key.clone());
                keys(child, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|child| keys(child, out)),
        _ => {}
    }
}

/// Keys no plan response may ever have: ids of people, coordinates, the
/// midpoint (P33, P43).
const FORBIDDEN_KEYS: [&str; 9] = [
    "creator_id",
    "couple_id",
    "author_id",
    "proposer_id",
    "user_id",
    "lat",
    "lng",
    "midpoint",
    "partner_gift_budget_vnd",
];

fn assert_no_forbidden_keys(res: &TestResponse) {
    let mut found = Vec::new();
    keys(&res.body, &mut found);
    for key in FORBIDDEN_KEYS {
        assert!(!found.iter().any(|k| k == key), "`{key}` in {}", res.text);
    }
}

async fn make_admin(pool: &PgPool, email: &str) {
    let changed = PgUserRepository::new(pool.clone())
        .set_role(&Email::parse(email).expect("valid email"), Role::Admin)
        .await
        .expect("set_role runs");
    assert!(changed);
}

async fn stored_location(pool: &PgPool, plan: &str, user: Uuid) -> Option<(f64, f64, String)> {
    sqlx::query_as::<_, (f64, f64, String)>(
        "SELECT lat, lng, source FROM date_plan_locations WHERE plan_id = $1 AND user_id = $2",
    )
    .bind(Uuid::parse_str(plan).expect("uuid"))
    .bind(user)
    .fetch_optional(pool)
    .await
    .expect("read location")
}

fn uuid(id: &str) -> Uuid {
    Uuid::parse_str(id).expect("uuid")
}

// ----------------------------------------------------------- create / get

#[sqlx::test]
async fn single_user_creates_surprise_plan(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = api_user(&app, "an@example.com").await;

    let res = create_plan(
        &app,
        &an.token,
        json!({
            "mode": "surprise",
            "starts_at": api_start(5),
            "outing_budget_vnd": 800000,
            "gift_budget_vnd": 300000,
            "partner_area": "Quận 3"
        }),
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    assert_eq!(res.headers[header::CACHE_CONTROL], "no-store");
    let body = &res.body;
    assert_eq!(body["mode"], "surprise");
    assert_eq!(body["status"], "active");
    assert_eq!(body["cancel_reason"], Value::Null);
    assert_eq!(body["outing_budget_vnd"], 800000);
    assert_eq!(body["my_gift_budget_vnd"], 300000);
    assert_eq!(body["partner_area"], "Quận 3");
    assert_eq!(body["partner_label"], Value::Null);
    assert_eq!(body["my_location_set"], false);
    assert_eq!(body["partner_location_set"], Value::Null);
    assert_eq!(body["items"], json!([]));
    assert_eq!(body["pending_pick"], Value::Null);
    assert_eq!(body["confirmed_item_id"], Value::Null);
    assert_no_forbidden_keys(&res);
    let starts_at: DateTime<Utc> = body["starts_at"]
        .as_str()
        .expect("starts_at")
        .parse()
        .expect("RFC 3339");
    assert_eq!(starts_at, default_start() + Duration::days(5));

    // The same detail comes back from GET.
    let id = body["id"].as_str().expect("id");
    let read = get_plan(&app, &an.token, id).await;
    assert_eq!(read.status, StatusCode::OK, "{}", read.text);
    assert_eq!(read.body, res.body);

    // "Thủ Đức (Quận 2, 9 cũ)" is stored as `Thủ Đức`.
    let res = create_plan(
        &app,
        &an.token,
        json!({
            "mode": "surprise",
            "starts_at": api_start(5),
            "outing_budget_vnd": 800000,
            "partner_area": "Thủ Đức"
        }),
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    assert_eq!(res.body["partner_area"], "Thủ Đức");
    assert_eq!(res.body["my_gift_budget_vnd"], Value::Null);

    // Together needs a couple.
    let res = create_plan(&app, &an.token, together(5)).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.text);
    assert_eq!(res.body["error"]["code"], "not_linked");
}

#[sqlx::test]
async fn create_validates_every_field(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = api_user(&app, "an@example.com").await;

    let res = create_plan(
        &app,
        &an.token,
        json!({
            "mode": "picnic",
            "starts_at": api_start(-1),
            "outing_budget_vnd": 49999,
            "gift_budget_vnd": 100000001,
            "partner_area": "Hà Nội"
        }),
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.text);
    assert_eq!(field_codes(&res, "mode"), json!(["invalid_choice"]));
    assert_eq!(field_codes(&res, "starts_at"), json!(["out_of_range"]));
    assert_eq!(
        field_codes(&res, "outing_budget_vnd"),
        json!(["out_of_range"])
    );
    assert_eq!(
        field_codes(&res, "gift_budget_vnd"),
        json!(["out_of_range"])
    );
    assert_eq!(field_codes(&res, "partner_area"), json!(["invalid_choice"]));

    // More than a year ahead.
    let res = create_plan(&app, &an.token, surprise(367)).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.text);
    assert_eq!(field_codes(&res, "starts_at"), json!(["out_of_range"]));

    // A partner area only goes with a surprise plan.
    let mut body = together(3);
    body["partner_area"] = json!("Quận 1");
    let res = create_plan(&app, &an.token, body).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.text);
    assert_eq!(field_codes(&res, "partner_area"), json!(["not_allowed"]));

    // Malformed JSON, a bad date, an unknown field or a missing one: 400.
    for body in [
        json!({ "mode": "surprise", "starts_at": "tomorrow", "outing_budget_vnd": 500000 }),
        json!({
            "mode": "surprise",
            "starts_at": api_start(1),
            "outing_budget_vnd": 500000,
            "creator_id": an.id
        }),
        json!({ "mode": "surprise", "starts_at": api_start(1) }),
    ] {
        let res = create_plan(&app, &an.token, body).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.text);
    }
    let list = list_plans(&app, &an.token, "").await;
    assert_eq!(list.body["total"], 0, "nothing was stored: {}", list.text);
}

#[sqlx::test]
async fn linked_user_creates_together_plan_and_partner_sees_it(pool: PgPool) {
    let c = api_couple(pool).await;
    let mut body = together(4);
    body["gift_budget_vnd"] = json!(AN_GIFT);
    let res = create_plan(&c.app, &c.an.token, body).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    assert_eq!(res.body["mode"], "together");
    assert_eq!(res.body["partner_area"], Value::Null);
    assert_eq!(res.body["partner_location_set"], false);
    let id = res.body["id"].as_str().expect("id").to_owned();

    let seen = get_plan(&c.app, &c.binh.token, &id).await;
    assert_eq!(seen.status, StatusCode::OK, "{}", seen.text);
    assert_eq!(seen.body["mode"], "together");
    assert_eq!(seen.body["starts_at"], res.body["starts_at"]);
    assert_eq!(seen.body["outing_budget_vnd"], 500000);
    assert_eq!(seen.body["my_gift_budget_vnd"], Value::Null);
    assert_eq!(seen.body["partner_location_set"], false);
    assert_no_forbidden_keys(&seen);

    let list = list_plans(&c.app, &c.binh.token, "").await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.text);
    assert_eq!(ids_of(&list), [id]);
    assert_eq!(list.body["total"], 1);
}

// ----------------------------------------------------------- visibility

#[sqlx::test]
async fn surprise_plan_is_404_for_partner_on_every_route(pool: PgPool) {
    let c = api_couple(pool).await;
    let mut body = surprise(6);
    body["gift_budget_vnd"] = json!(AN_GIFT);
    body["partner_area"] = json!("Gò Vấp");
    let id = plan_id(&c.app, &c.an.token, body).await;
    let unknown = Uuid::new_v4().to_string();
    let pick = Uuid::new_v4();
    let item = Uuid::new_v4();

    // Bình gets exactly what a plan that does not exist gives.
    for plan in [id.as_str(), unknown.as_str()] {
        let chat = [
            c.app
                .post(&format!("/api/v1/date-plans/{plan}/items"))
                .bearer(&c.binh.token)
                .json(&json!({ "quick_code": "looks_good" }))
                .send()
                .await,
            c.app
                .post(&format!("/api/v1/date-plans/{plan}/picks"))
                .bearer(&c.binh.token)
                .json(&json!({ "item_id": item }))
                .send()
                .await,
            c.app
                .post(&format!("/api/v1/date-plans/{plan}/picks/{pick}/respond"))
                .bearer(&c.binh.token)
                .json(&json!({ "accept": true }))
                .send()
                .await,
            c.app
                .delete(&format!("/api/v1/date-plans/{plan}/picks/{pick}"))
                .bearer(&c.binh.token)
                .send()
                .await,
            c.app
                .post(&format!("/api/v1/date-plans/{plan}/confirm"))
                .bearer(&c.binh.token)
                .json(&json!({ "custom_name": "Quán A", "custom_address": "1 Lê Lợi" }))
                .send()
                .await,
        ];
        let responses = [
            get_plan(&c.app, &c.binh.token, plan).await,
            patch_plan(
                &c.app,
                &c.binh.token,
                plan,
                json!({ "outing_budget_vnd": 600000 }),
            )
            .await,
            delete_plan(&c.app, &c.binh.token, plan).await,
            put_gift(&c.app, &c.binh.token, plan, json!(1000)).await,
            put_location(&c.app, &c.binh.token, plan, json!({ "area": "Quận 1" })).await,
        ];
        for res in responses.into_iter().chain(chat) {
            assert_eq!(res.status, StatusCode::NOT_FOUND, "{plan}: {}", res.text);
            assert_eq!(
                res.body,
                json!({"error": {"code": "not_found", "message": "Không tìm thấy nội dung này."}})
            );
        }
    }
    for scope in ["", "?scope=upcoming", "?scope=past"] {
        let list = list_plans(&c.app, &c.binh.token, scope).await;
        assert_eq!(list.status, StatusCode::OK, "{}", list.text);
        assert_eq!(list.body["total"], 0, "{scope}: {}", list.text);
        assert!(!list.text.contains(&id));
    }

    // An still has it, untouched.
    let mine = get_plan(&c.app, &c.an.token, &id).await;
    assert_eq!(mine.status, StatusCode::OK, "{}", mine.text);
    assert_eq!(mine.body["status"], "active");
    assert_eq!(mine.body["outing_budget_vnd"], 500000);
    assert_eq!(mine.body["my_gift_budget_vnd"], AN_GIFT);
    assert_eq!(mine.body["partner_area"], "Gò Vấp");
    assert_eq!(mine.body["my_location_set"], false);
}

#[sqlx::test]
async fn stranger_and_admin_get_404_for_together_plan(pool: PgPool) {
    let c = api_couple(pool.clone()).await;
    make_admin(&pool, "chi@example.com").await;
    let id = plan_id(&c.app, &c.an.token, together(3)).await;

    let responses = [
        get_plan(&c.app, &c.chi.token, &id).await,
        patch_plan(
            &c.app,
            &c.chi.token,
            &id,
            json!({ "outing_budget_vnd": 600000 }),
        )
        .await,
        delete_plan(&c.app, &c.chi.token, &id).await,
        put_gift(&c.app, &c.chi.token, &id, json!(1000)).await,
        put_location(&c.app, &c.chi.token, &id, json!({ "area": "Quận 1" })).await,
    ];
    for res in responses {
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.text);
    }
    let list = list_plans(&c.app, &c.chi.token, "").await;
    assert_eq!(list.body["total"], 0, "{}", list.text);

    // A malformed id is just another unknown id.
    let res = get_plan(&c.app, &c.an.token, "not-a-uuid").await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.text);
    // Nothing changed for the couple.
    let seen = get_plan(&c.app, &c.binh.token, &id).await;
    assert_eq!(seen.body["status"], "active");
    assert_eq!(seen.body["outing_budget_vnd"], 500000);
    assert_eq!(seen.body["my_location_set"], false);
    assert_eq!(seen.body["partner_location_set"], false);
}

// ----------------------------------------------------------- gift budget

#[sqlx::test]
async fn gift_budget_is_never_returned_to_partner(pool: PgPool) {
    let c = api_couple(pool).await;
    let mut body = together(3);
    body["gift_budget_vnd"] = json!(AN_GIFT);
    let id = plan_id(&c.app, &c.an.token, body).await;
    // A second plan whose gift budget An sets later.
    let other = plan_id(&c.app, &c.an.token, together(4)).await;
    let res = put_gift(&c.app, &c.an.token, &other, json!(AN_GIFT)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body, json!({ "amount_vnd": AN_GIFT }));

    let needle = AN_GIFT.to_string();
    for path in [
        format!("/api/v1/date-plans/{id}"),
        format!("/api/v1/date-plans/{other}"),
        "/api/v1/date-plans".to_owned(),
        "/api/v1/date-plans?scope=upcoming".to_owned(),
        "/api/v1/date-plans?scope=past".to_owned(),
    ] {
        let res = c.app.get(&path).bearer(&c.binh.token).send().await;
        assert_eq!(res.status, StatusCode::OK, "{path}: {}", res.text);
        assert!(!res.text.contains(&needle), "{path} leaks: {}", res.text);
    }
    // Bình's own writes answer with his own data only.
    let edited = patch_plan(
        &c.app,
        &c.binh.token,
        &id,
        json!({ "outing_budget_vnd": 600000 }),
    )
    .await;
    assert_eq!(edited.status, StatusCode::OK, "{}", edited.text);
    assert!(!edited.text.contains(&needle), "{}", edited.text);
    let gift = put_gift(&c.app, &c.binh.token, &id, json!(1000)).await;
    assert!(!gift.text.contains(&needle), "{}", gift.text);

    let mine = get_plan(&c.app, &c.an.token, &id).await;
    assert_eq!(mine.body["my_gift_budget_vnd"], AN_GIFT);
}

#[sqlx::test]
async fn each_partner_has_own_gift_budget(pool: PgPool) {
    let c = api_couple(pool).await;
    let mut body = together(3);
    body["gift_budget_vnd"] = json!(AN_GIFT);
    let id = plan_id(&c.app, &c.an.token, body).await;
    let gift_of = |token: String| {
        let app = &c.app;
        let id = id.clone();
        async move { get_plan(app, &token, &id).await.body["my_gift_budget_vnd"].clone() }
    };

    let res = put_gift(&c.app, &c.binh.token, &id, json!(300000)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body, json!({ "amount_vnd": 300000 }));
    assert_eq!(gift_of(c.binh.token.clone()).await, 300000);
    assert_eq!(gift_of(c.an.token.clone()).await, AN_GIFT);

    // `null` deletes only Bình's.
    let res = put_gift(&c.app, &c.binh.token, &id, Value::Null).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body, json!({ "amount_vnd": null }));
    assert_eq!(gift_of(c.binh.token.clone()).await, Value::Null);
    assert_eq!(gift_of(c.an.token.clone()).await, AN_GIFT);

    // 0 is a valid budget; out of range and a missing field are not.
    let res = put_gift(&c.app, &c.binh.token, &id, json!(0)).await;
    assert_eq!(res.body, json!({ "amount_vnd": 0 }), "{}", res.text);
    for amount in [json!(-1), json!(100000001)] {
        let res = put_gift(&c.app, &c.binh.token, &id, amount).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.text);
        assert_eq!(field_codes(&res, "amount_vnd"), json!(["out_of_range"]));
    }
    let res = c
        .app
        .put(&format!("/api/v1/date-plans/{id}/my-gift-budget"))
        .bearer(&c.binh.token)
        .json(&json!({}))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.text);
    assert_eq!(field_codes(&res, "amount_vnd"), json!(["required"]));
    assert_eq!(gift_of(c.binh.token.clone()).await, 0);
}

// --------------------------------------------------------------- location

#[sqlx::test]
async fn partner_location_is_only_a_flag(pool: PgPool) {
    let c = api_couple(pool).await;
    let id = plan_id(&c.app, &c.an.token, together(3)).await;

    let res = put_location(
        &c.app,
        &c.an.token,
        &id,
        json!({ "lat": 10.812345, "lng": 106.634567 }),
    )
    .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    assert!(res.bytes.is_empty());

    let seen = get_plan(&c.app, &c.binh.token, &id).await;
    assert_eq!(seen.body["my_location_set"], false, "{}", seen.text);
    assert_eq!(seen.body["partner_location_set"], true, "{}", seen.text);
    assert_no_forbidden_keys(&seen);
    for needle in ["10.81", "106.63", "10.812345", "106.634567"] {
        assert!(!seen.text.contains(needle), "{needle}: {}", seen.text);
    }
    let mine = get_plan(&c.app, &c.an.token, &id).await;
    assert_eq!(mine.body["my_location_set"], true);
    assert_eq!(mine.body["partner_location_set"], false);

    // Bình chooses an area: An sees a flag, never the area.
    let res = put_location(&c.app, &c.binh.token, &id, json!({ "area": "Bình Thạnh" })).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    let mine = get_plan(&c.app, &c.an.token, &id).await;
    assert_eq!(mine.body["partner_location_set"], true);
    assert!(!mine.text.contains("Bình Thạnh"), "{}", mine.text);
    assert_no_forbidden_keys(&mine);
}

#[sqlx::test]
async fn location_is_rounded_to_two_decimals(pool: PgPool) {
    let c = api_couple(pool.clone()).await;
    let id = plan_id(&c.app, &c.an.token, together(3)).await;

    let res = put_location(
        &c.app,
        &c.an.token,
        &id,
        json!({ "lat": 10.77649, "lng": 106.70351 }),
    )
    .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    assert_eq!(
        stored_location(&pool, &id, c.an.id).await,
        Some((10.78, 106.70, "gps".to_owned()))
    );

    // An area stores its centre; the new location replaces the old one.
    let res = put_location(&c.app, &c.an.token, &id, json!({ "area": "Thủ Đức" })).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    let centre = Areas::centre("Thủ Đức").expect("known area");
    let area_row = Some((centre.lat, centre.lng, "area".to_owned()));
    assert_eq!(stored_location(&pool, &id, c.an.id).await, area_row);
    assert_eq!(location_rows(&pool, uuid(&id)).await, 1);

    // Exactly one of the two shapes, inside the Saigon box.
    for (body, field, code) in [
        (json!({}), "location", "exactly_one"),
        (
            json!({ "lat": 10.77, "lng": 106.70, "area": "Quận 1" }),
            "location",
            "exactly_one",
        ),
        (json!({ "lat": 10.77 }), "lng", "required"),
        (json!({ "lng": 106.70 }), "lat", "required"),
        (
            json!({ "lat": 21.03, "lng": 105.85 }),
            "lat",
            "out_of_range",
        ),
        (json!({ "lat": 10.77, "lng": 107.5 }), "lng", "out_of_range"),
        (json!({ "area": "Hà Nội" }), "area", "invalid_choice"),
        (
            json!({ "area": "Thủ Đức (Quận 2, 9 cũ)" }),
            "area",
            "invalid_choice",
        ),
    ] {
        let res = put_location(&c.app, &c.an.token, &id, body.clone()).await;
        assert_eq!(
            res.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{body}: {}",
            res.text
        );
        assert_eq!(
            field_codes(&res, field),
            json!([code]),
            "{body}: {}",
            res.text
        );
    }
    // The stored location did not change.
    assert_eq!(stored_location(&pool, &id, c.an.id).await, area_row);
}

#[sqlx::test]
async fn location_is_not_written_to_request_log(pool: PgPool) {
    let c = api_couple(pool).await;
    let id = plan_id(&c.app, &c.an.token, together(3)).await;
    let logs = CapturedLogs::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(logs.clone())
        .with_ansi(false)
        .with_max_level(tracing::Level::TRACE)
        .finish();

    let (gps, area, invalid) = {
        // `#[sqlx::test]` runs on a current-thread runtime: the guard covers
        // every request below.
        let _guard = tracing::subscriber::set_default(subscriber);
        (
            put_location(
                &c.app,
                &c.an.token,
                &id,
                json!({ "lat": 10.812345, "lng": 106.634567 }),
            )
            .await,
            put_location(&c.app, &c.binh.token, &id, json!({ "area": "Gò Vấp" })).await,
            put_location(
                &c.app,
                &c.an.token,
                &id,
                json!({ "lat": 10.912345, "lng": 99.123456 }),
            )
            .await,
        )
    };

    assert_eq!(gps.status, StatusCode::NO_CONTENT, "{}", gps.text);
    assert_eq!(area.status, StatusCode::NO_CONTENT, "{}", area.text);
    assert_eq!(
        invalid.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        invalid.text
    );
    let logged = logs.text();
    assert!(
        logged.contains("my-location"),
        "the requests were logged: {logged}"
    );
    for needle in [
        "10.812345",
        "106.634567",
        // The rounded value that is stored (code review #5). Only the
        // longitude: "10.81" could match an unrelated number such as a
        // latency.
        "106.63",
        "10.912345",
        "99.123456",
        "Gò Vấp",
    ] {
        assert!(!logged.contains(needle), "log leaks `{needle}`: {logged}");
    }
}

#[sqlx::test]
async fn eleventh_location_update_in_an_hour_is_rate_limited(pool: PgPool) {
    let c = api_couple(pool).await;
    let id = plan_id(&c.app, &c.an.token, together(3)).await;
    let other = plan_id(&c.app, &c.an.token, together(4)).await;
    let area = |name: &str| json!({ "area": name });

    for n in 0..10 {
        let res = put_location(&c.app, &c.an.token, &id, area("Quận 1")).await;
        assert_eq!(
            res.status,
            StatusCode::NO_CONTENT,
            "update {n}: {}",
            res.text
        );
    }
    let res = put_location(&c.app, &c.an.token, &id, area("Quận 3")).await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS, "{}", res.text);
    assert_eq!(res.body["error"]["code"], "rate_limited");
    assert_eq!(res.headers[header::RETRY_AFTER], "3600");
    assert_eq!(
        stored_location(&c.app.state.db, &id, c.an.id)
            .await
            .map(|(lat, lng, _)| (lat, lng)),
        Areas::centre("Quận 1").map(|p| (p.lat, p.lng)),
        "the refused update changed nothing"
    );

    // Per person and per plan: the other plan and Bình are not limited.
    let res = put_location(&c.app, &c.an.token, &other, area("Quận 3")).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    let res = put_location(&c.app, &c.binh.token, &id, area("Quận 3")).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);

    // An hour later the limit is lifted.
    c.app.clock.advance(Duration::minutes(61));
    let an = sign_in(&c.app, "an@example.com").await;
    let res = put_location(&c.app, &an, &id, area("Quận 3")).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
}

// ------------------------------------------------------------ update

#[sqlx::test]
async fn either_partner_edits_time_and_a_system_item_appears(pool: PgPool) {
    let c = api_couple(pool).await;
    let id = plan_id(&c.app, &c.an.token, together(3)).await;

    let res = patch_plan(
        &c.app,
        &c.an.token,
        &id,
        json!({ "starts_at": api_start(4) }),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let starts_at: DateTime<Utc> = res.body["starts_at"]
        .as_str()
        .expect("time")
        .parse()
        .expect("RFC 3339");
    assert_eq!(starts_at, default_start() + Duration::days(4));
    let items = res.body["items"].as_array().expect("items").clone();
    assert_eq!(items.len(), 1, "{}", res.text);
    assert_eq!(items[0]["kind"], "system");
    assert_eq!(items[0]["system_code"], "time_changed");
    assert_eq!(items[0]["author"], "me");
    assert_eq!(items[0]["seq"], 1);
    assert_eq!(items[0]["place"], Value::Null);
    assert_eq!(items[0]["custom"], Value::Null);
    assert_eq!(items[0]["quick_code"], Value::Null);
    assert!(items[0]["created_at"].is_string());

    let seen = get_plan(&c.app, &c.binh.token, &id).await;
    assert_eq!(seen.body["items"][0]["author"], "partner", "{}", seen.text);
    assert_eq!(seen.body["starts_at"], res.body["starts_at"]);
    assert_no_forbidden_keys(&seen);

    // Bình changes the outing budget: An reads it as the partner's line.
    let res = patch_plan(
        &c.app,
        &c.binh.token,
        &id,
        json!({ "outing_budget_vnd": 900000 }),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let mine = get_plan(&c.app, &c.an.token, &id).await;
    assert_eq!(mine.body["outing_budget_vnd"], 900000);
    let items = mine.body["items"].as_array().expect("items");
    assert_eq!(items.len(), 2, "{}", mine.text);
    assert_eq!(items[1]["system_code"], "budget_changed");
    assert_eq!(items[1]["author"], "partner");

    // Validation and mode rules.
    let res = patch_plan(
        &c.app,
        &c.an.token,
        &id,
        json!({ "starts_at": api_start(-1), "outing_budget_vnd": 1 }),
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.text);
    assert_eq!(field_codes(&res, "starts_at"), json!(["out_of_range"]));
    assert_eq!(
        field_codes(&res, "outing_budget_vnd"),
        json!(["out_of_range"])
    );
    let res = patch_plan(
        &c.app,
        &c.an.token,
        &id,
        json!({ "partner_area": "Quận 1" }),
    )
    .await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.text);
    assert_eq!(res.body["error"]["code"], "wrong_mode");

    // A surprise plan: the area can be set and cleared, no chat lines.
    let surprise_id = plan_id(&c.app, &c.an.token, surprise(3)).await;
    let res = patch_plan(
        &c.app,
        &c.an.token,
        &surprise_id,
        json!({ "partner_area": "Quận 7", "starts_at": api_start(5) }),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["partner_area"], "Quận 7");
    assert_eq!(res.body["items"], json!([]));
    let res = patch_plan(
        &c.app,
        &c.an.token,
        &surprise_id,
        json!({ "partner_area": null }),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["partner_area"], Value::Null);
    let res = patch_plan(
        &c.app,
        &c.an.token,
        &surprise_id,
        json!({ "partner_area": "Đà Lạt" }),
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.text);
    assert_eq!(field_codes(&res, "partner_area"), json!(["invalid_choice"]));
}

#[sqlx::test]
async fn patch_counts_against_the_chat_limit_only_when_it_changes_something(pool: PgPool) {
    let c = api_couple(pool).await;
    let id = plan_id(&c.app, &c.an.token, together(3)).await;
    let budget = |vnd: i64| json!({ "outing_budget_vnd": vnd });

    // PATCHes that change nothing are free and write no line.
    for body in [json!({}), budget(500000)] {
        for _ in 0..5 {
            let res = patch_plan(&c.app, &c.binh.token, &id, body.clone()).await;
            assert_eq!(res.status, StatusCode::OK, "{}", res.text);
            assert_eq!(res.body["items"], json!([]), "{}", res.text);
        }
    }

    // 60 real changes in 10 minutes pass; repeated lines are merged.
    for n in 0..60 {
        let vnd = if n % 2 == 0 { 600000 } else { 700000 };
        let res = patch_plan(&c.app, &c.binh.token, &id, budget(vnd)).await;
        assert_eq!(res.status, StatusCode::OK, "change {n}: {}", res.text);
    }
    let seen = get_plan(&c.app, &c.an.token, &id).await;
    let items = seen.body["items"].as_array().expect("items");
    assert_eq!(items.len(), 1, "one merged line: {}", seen.text);
    assert_eq!(items[0]["system_code"], "budget_changed");
    assert_eq!(seen.body["outing_budget_vnd"], 700000);

    // The 61st change is refused and changes nothing.
    let res = patch_plan(&c.app, &c.binh.token, &id, budget(800000)).await;
    assert_eq!(res.status, StatusCode::TOO_MANY_REQUESTS, "{}", res.text);
    assert_eq!(res.body["error"]["code"], "rate_limited");
    assert_eq!(res.headers[header::RETRY_AFTER], "600");
    let seen = get_plan(&c.app, &c.an.token, &id).await;
    assert_eq!(seen.body["outing_budget_vnd"], 700000);
    // A PATCH that changes nothing still answers while Bình is limited.
    let res = patch_plan(&c.app, &c.binh.token, &id, budget(700000)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    // An has her own counter.
    let res = patch_plan(&c.app, &c.an.token, &id, budget(800000)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);

    c.app.clock.advance(Duration::minutes(11));
    let res = patch_plan(&c.app, &c.binh.token, &id, budget(900000)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
}

// ------------------------------------------------------------ cancel

#[sqlx::test]
async fn cancel_is_idempotent_and_deletes_locations(pool: PgPool) {
    let c = api_couple(pool.clone()).await;
    let id = plan_id(&c.app, &c.an.token, together(3)).await;
    for user in [&c.an, &c.binh] {
        let res = put_location(&c.app, &user.token, &id, json!({ "area": "Quận 1" })).await;
        assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    }
    assert_eq!(location_rows(&pool, uuid(&id)).await, 2);

    // Either partner may cancel, and a repeat is a no-op.
    for _ in 0..2 {
        let res = delete_plan(&c.app, &c.binh.token, &id).await;
        assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    }
    assert_eq!(location_rows(&pool, uuid(&id)).await, 0);
    let seen = get_plan(&c.app, &c.an.token, &id).await;
    assert_eq!(
        seen.status,
        StatusCode::OK,
        "kept as history: {}",
        seen.text
    );
    assert_eq!(seen.body["status"], "cancelled");
    assert_eq!(seen.body["cancel_reason"], "by_user");
    assert_eq!(seen.body["my_location_set"], false);

    // A cancelled plan is read only.
    for res in [
        patch_plan(
            &c.app,
            &c.an.token,
            &id,
            json!({ "outing_budget_vnd": 600000 }),
        )
        .await,
        put_gift(&c.app, &c.an.token, &id, json!(1000)).await,
        put_location(&c.app, &c.an.token, &id, json!({ "area": "Quận 1" })).await,
    ] {
        assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.text);
        assert_eq!(res.body["error"]["code"], "plan_closed");
    }

    // A plan that has started cannot be cancelled or changed.
    let started = plan_id(&c.app, &c.an.token, together(1)).await;
    c.app.clock.advance(Duration::days(2));
    let an = sign_in(&c.app, "an@example.com").await;
    for res in [
        delete_plan(&c.app, &an, &started).await,
        patch_plan(&c.app, &an, &started, json!({})).await,
        put_gift(&c.app, &an, &started, json!(1000)).await,
        put_location(&c.app, &an, &started, json!({ "area": "Quận 1" })).await,
    ] {
        assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.text);
        assert_eq!(res.body["error"]["code"], "plan_closed");
    }
    // Cancelling a cancelled plan again still answers 204.
    let res = delete_plan(&c.app, &an, &id).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
}

// ------------------------------------------------------------- list

#[sqlx::test]
async fn list_splits_upcoming_and_past_with_cancelled_in_past(pool: PgPool) {
    let c = api_couple(pool).await;
    let soon = plan_id(&c.app, &c.an.token, together(2)).await;
    let later = plan_id(&c.app, &c.binh.token, together(5)).await;
    let cancelled = plan_id(&c.app, &c.an.token, together(4)).await;
    let started = plan_id(&c.app, &c.an.token, together(1)).await;
    let mine_only = plan_id(&c.app, &c.an.token, surprise(3)).await;
    let res = delete_plan(&c.app, &c.an.token, &cancelled).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    c.app.clock.advance(Duration::days(1) + Duration::hours(1));
    let an = sign_in(&c.app, "an@example.com").await;
    let binh = sign_in(&c.app, "binh@example.com").await;

    let upcoming = list_plans(&c.app, &an, "?scope=upcoming").await;
    assert_eq!(upcoming.status, StatusCode::OK, "{}", upcoming.text);
    assert_eq!(
        ids_of(&upcoming),
        [soon.clone(), mine_only.clone(), later.clone()]
    );
    assert_eq!(upcoming.body["total"], 3);
    let first = &upcoming.body["items"][0];
    assert_eq!(first["mode"], "together");
    assert_eq!(first["status"], "active");
    assert_eq!(first["outing_budget_vnd"], 500000);
    assert_eq!(first["confirmed_place_name"], Value::Null);
    assert!(first["starts_at"].is_string());
    // The default scope is `upcoming`.
    let default = list_plans(&c.app, &an, "").await;
    assert_eq!(ids_of(&default), ids_of(&upcoming));

    // Past: latest start first; the cancelled plan is there with its label.
    let past = list_plans(&c.app, &an, "?scope=past").await;
    assert_eq!(ids_of(&past), [cancelled.clone(), started.clone()]);
    assert_eq!(past.body["items"][0]["status"], "cancelled");
    assert_eq!(past.body["items"][1]["status"], "active");

    // Bình sees the same lists without An's surprise plan.
    let theirs = list_plans(&c.app, &binh, "?scope=upcoming").await;
    assert_eq!(ids_of(&theirs), [soon, later]);
    let theirs = list_plans(&c.app, &binh, "?scope=past").await;
    assert_eq!(ids_of(&theirs), [cancelled, started]);

    // Paging and query errors (DECISIONS #28).
    let page = list_plans(&c.app, &an, "?scope=upcoming&per_page=2&page=2").await;
    assert_eq!(ids_of(&page), [ids_of(&upcoming)[2].clone()]);
    assert_eq!(page.body["page"], 2);
    assert_eq!(page.body["per_page"], 2);
    assert_eq!(page.body["total"], 3);
    let res = list_plans(&c.app, &an, "?scope=soon&per_page=0").await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.text);
    assert_eq!(field_codes(&res, "scope"), json!(["invalid_choice"]));
    assert_eq!(field_codes(&res, "per_page"), json!(["out_of_range"]));
    let res = list_plans(&c.app, &an, "?scope=past&scope=upcoming").await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.text);
}

/// The `cancel_reason` of a listed plan, panicking unless the row is there
/// and carries the field (`null` included).
fn listed_cancel_reason(list: &TestResponse, id: &str) -> Value {
    let row = list.body["items"]
        .as_array()
        .unwrap_or_else(|| panic!("no items: {}", list.text))
        .iter()
        .find(|item| item["id"] == id)
        .unwrap_or_else(|| panic!("{id} not listed: {}", list.text));
    row.get("cancel_reason")
        .unwrap_or_else(|| panic!("no cancel_reason: {row}"))
        .clone()
}

/// DECISIONS #47: list rows carry the same `cancel_reason` as the detail.
#[sqlx::test]
async fn list_rows_carry_cancel_reason(pool: PgPool) {
    let c = api_couple(pool).await;
    let by_user = plan_id(&c.app, &c.an.token, together(2)).await;
    let by_unlink = plan_id(&c.app, &c.binh.token, together(3)).await;
    let surprise = plan_id(&c.app, &c.an.token, surprise(4)).await;

    // Not cancelled: the field is there and `null`, for both partners.
    for token in [&c.an.token, &c.binh.token] {
        let upcoming = list_plans(&c.app, token, "?scope=upcoming").await;
        assert_eq!(upcoming.status, StatusCode::OK, "{}", upcoming.text);
        assert_eq!(listed_cancel_reason(&upcoming, &by_user), Value::Null);
        assert_eq!(listed_cancel_reason(&upcoming, &by_unlink), Value::Null);
    }
    let an_upcoming = list_plans(&c.app, &c.an.token, "?scope=upcoming").await;
    assert_eq!(listed_cancel_reason(&an_upcoming, &surprise), Value::Null);

    // Cancelled by a user: `by_user` for both, as in the detail.
    let res = delete_plan(&c.app, &c.an.token, &by_user).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    for token in [&c.an.token, &c.binh.token] {
        let past = list_plans(&c.app, token, "?scope=past").await;
        assert_eq!(listed_cancel_reason(&past, &by_user), "by_user");
        let detail = get_plan(&c.app, token, &by_user).await;
        assert_eq!(detail.body["cancel_reason"], "by_user");
    }

    // Cancelled by unlinking: `unlinked` for both former partners.
    let res = c
        .app
        .delete("/api/v1/couple")
        .bearer(&c.binh.token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    for token in [&c.an.token, &c.binh.token] {
        let past = list_plans(&c.app, token, "?scope=past").await;
        assert_eq!(listed_cancel_reason(&past, &by_unlink), "unlinked");
        assert_eq!(listed_cancel_reason(&past, &by_user), "by_user");
        let detail = get_plan(&c.app, token, &by_unlink).await;
        assert_eq!(detail.body["cancel_reason"], "unlinked");
    }
    // The surprise plan stays An's alone, now cancelled by the unlink.
    let an_past = list_plans(&c.app, &c.an.token, "?scope=past").await;
    assert_eq!(listed_cancel_reason(&an_past, &surprise), "unlinked");
    let binh_past = list_plans(&c.app, &c.binh.token, "?scope=past").await;
    assert!(
        !ids_of(&binh_past).contains(&surprise),
        "{}",
        binh_past.text
    );
}

#[sqlx::test]
async fn list_and_detail_show_confirmed_places_and_cards(pool: PgPool) {
    let c = api_couple(pool.clone()).await;
    let repo = PgDatePlanRepository::new(pool.clone());
    let cafe = place(&pool, "Cà phê Mây", false).await;
    let later_hidden = place(&pool, "Quán Gió", false).await;
    let start = default_start();

    let catalogue = plan_id(&c.app, &c.an.token, surprise(3)).await;
    repo.confirm_surprise(uuid(&catalogue), c.an.id, &ItemContent::Place(cafe), start)
        .await
        .expect("confirm catalogue place");
    let custom = plan_id(&c.app, &c.an.token, surprise(4)).await;
    let custom_place = CustomPlace::parse("Nhà Bí Mật", "9 Hẻm Nhỏ").expect("valid");
    repo.confirm_surprise(
        uuid(&custom),
        c.an.id,
        &ItemContent::Custom(custom_place),
        start,
    )
    .await
    .expect("confirm custom place");

    let list = list_plans(&c.app, &c.an.token, "").await;
    let names: Vec<(String, Value)> = list.body["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|i| {
            (
                i["id"].as_str().expect("id").to_owned(),
                i["confirmed_place_name"].clone(),
            )
        })
        .collect();
    assert_eq!(
        names,
        vec![
            (catalogue.clone(), json!("Cà phê Mây")),
            (custom.clone(), json!("Nhà Bí Mật")),
        ]
    );

    // The chat of a together plan renders every kind of line.
    let chat = plan_id(&c.app, &c.an.token, together(5)).await;
    let chat_id = uuid(&chat);
    let card = repo
        .add_item(chat_id, c.an.id, &ItemContent::Place(later_hidden), start)
        .await
        .expect("card");
    let typed = CustomPlace::parse("Quán Nhà", "1 Lê Lợi").expect("valid");
    repo.add_item(chat_id, c.binh.id, &ItemContent::Custom(typed), start)
        .await
        .expect("custom card");
    repo.add_item(
        chat_id,
        c.binh.id,
        &ItemContent::QuickReply(QuickReply::TooFar),
        start,
    )
    .await
    .expect("quick reply");
    let pick = repo
        .propose_pick(chat_id, c.binh.id, card.id, start)
        .await
        .expect("pick");
    sqlx::query("UPDATE places SET hidden_at = now() WHERE id = $1")
        .bind(later_hidden)
        .execute(&pool)
        .await
        .expect("hide place");

    let seen = get_plan(&c.app, &c.an.token, &chat).await;
    assert_eq!(seen.status, StatusCode::OK, "{}", seen.text);
    assert_no_forbidden_keys(&seen);
    let items = seen.body["items"].as_array().expect("items");
    assert_eq!(items.len(), 3, "{}", seen.text);
    assert_eq!(items[0]["kind"], "place");
    assert_eq!(items[0]["author"], "me");
    assert_eq!(items[0]["place"]["id"], later_hidden.to_string());
    assert_eq!(items[0]["place"]["name"], "Quán Gió");
    assert_eq!(items[0]["place"]["district"], "Quận 1");
    assert_eq!(
        items[0]["place"]["available"], false,
        "hidden later: dimmed"
    );
    assert_eq!(items[0]["custom"], Value::Null);
    assert_eq!(items[1]["kind"], "place");
    assert_eq!(items[1]["author"], "partner");
    assert_eq!(items[1]["place"], Value::Null);
    assert_eq!(
        items[1]["custom"],
        json!({ "name": "Quán Nhà", "address": "1 Lê Lợi" })
    );
    assert_eq!(items[2]["kind"], "quick_reply");
    assert_eq!(items[2]["quick_code"], "too_far");
    assert_eq!(items[2]["system_code"], Value::Null);
    assert_eq!(
        seen.body["pending_pick"],
        json!({
            "id": pick.id.to_string(),
            "item_id": card.id.to_string(),
            "proposed_by": "partner"
        })
    );
    let theirs = get_plan(&c.app, &c.binh.token, &chat).await;
    assert_eq!(theirs.body["pending_pick"]["proposed_by"], "me");
    assert_eq!(theirs.body["items"][0]["author"], "partner");

    // A surprise plan's confirmed card is in its detail.
    let detail = get_plan(&c.app, &c.an.token, &catalogue).await;
    let items = detail.body["items"].as_array().expect("items");
    assert_eq!(items.len(), 1, "{}", detail.text);
    assert_eq!(items[0]["place"]["available"], true);
    assert_eq!(detail.body["confirmed_item_id"], items[0]["id"]);
}

// --------------------------------------------------------------- misc

#[sqlx::test]
async fn areas_lists_names_only(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = api_user(&app, "an@example.com").await;
    let res = app.get("/api/v1/areas").bearer(&an.token).send().await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.headers[header::CACHE_CONTROL], "no-store");
    let names: Vec<&str> = Areas::names().collect();
    assert_eq!(res.body, json!(names));
}

#[sqlx::test]
async fn routes_require_token_and_are_no_store(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = api_user(&app, "an@example.com").await;
    let id = plan_id(&app, &an.token, surprise(3)).await;
    let plan = format!("/api/v1/date-plans/{id}");
    let gift = format!("{plan}/my-gift-budget");
    let location = format!("{plan}/my-location");
    let area = json!({ "area": "Quận 1" });

    let anonymous = [
        app.get("/api/v1/date-plans").send().await,
        app.post("/api/v1/date-plans")
            .json(&surprise(3))
            .send()
            .await,
        app.get(&plan).send().await,
        app.patch(&plan).json(&json!({})).send().await,
        app.delete(&plan).send().await,
        app.put(&gift)
            .json(&json!({ "amount_vnd": 1 }))
            .send()
            .await,
        app.put(&location).json(&area).send().await,
        app.get("/api/v1/areas").send().await,
    ];
    for res in anonymous {
        assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{}", res.text);
        assert_eq!(res.headers[header::CACHE_CONTROL], "no-store");
    }

    let unknown = format!("/api/v1/date-plans/{}", Uuid::new_v4());
    let signed_in = [
        app.get("/api/v1/date-plans").bearer(&an.token).send().await,
        app.get(&plan).bearer(&an.token).send().await,
        app.patch(&plan)
            .bearer(&an.token)
            .json(&json!({}))
            .send()
            .await,
        app.put(&gift)
            .bearer(&an.token)
            .json(&json!({ "amount_vnd": 1 }))
            .send()
            .await,
        app.put(&location)
            .bearer(&an.token)
            .json(&area)
            .send()
            .await,
        app.delete(&plan).bearer(&an.token).send().await,
        app.get(&unknown).bearer(&an.token).send().await,
        app.post("/api/v1/date-plans")
            .bearer(&an.token)
            .json(&json!({}))
            .send()
            .await,
    ];
    for res in signed_in {
        assert_ne!(res.status, StatusCode::UNAUTHORIZED, "{}", res.text);
        assert_eq!(res.headers[header::CACHE_CONTROL], "no-store");
    }
}
