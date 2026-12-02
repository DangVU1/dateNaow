//! Date plans (plan 3, Task 4): the PostgreSQL repository. Visibility is
//! part of every query (P31), the chat sequence is assigned under the plan's
//! row lock, one pending pick per plan is enforced by the database (P36,
//! P40), and locations and gift budgets are per person (P32, P33).

use chrono::{DateTime, Duration, Utc};
use sqlx::PgPool;
use uuid::Uuid;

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
    assert_eq!(updated.starts_at, new_start);
    assert_eq!(updated.outing_budget_vnd, 800_000);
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
    repo.update(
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
    assert_eq!(set.partner_area.as_deref(), Some("Gò Vấp"));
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
    assert_eq!(cleared.partner_area, None);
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
