//! Unlinking cancels the couple's upcoming date plans (plan 3 Task 8, P41)
//! and the hourly sweep deletes stale locations (P48, DECISIONS #39).
//!
//! Inside the unlink transaction every upcoming plan of the couple (together
//! plans and surprise plans created while linked) is cancelled with
//! `cancel_reason = 'unlinked'`, its pending pick is cancelled and its
//! locations are deleted. Past plans stay as history for both.
//!
//! The race tests run an unlink and an accept, a pick or a plan creation at
//! the same time, 20 rounds each (Review Focus 5). A gate transaction holds
//! the couple row until both requests are seen waiting on it, and the rounds
//! alternate which one queues first, so both orders are tested and the two
//! requests always overlap. A deadlock would surface as a 500 (PostgreSQL
//! aborts one side with 40P01), so every response status is checked, and
//! the database must never hold an active upcoming plan of a split couple.
//!
//! The `TestApp` clock starts at 2026-11-25T09:00:00Z; plans here start
//! three days later unless a test says otherwise.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration as StdDuration;

use axum::http::StatusCode;
use chrono::{DateTime, Duration, Utc};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::date_plans::infrastructure::{PgDatePlanRepository, run_location_sweep};
use datenaow::shared::clock::Clock;

use crate::common::{TestApp, TestRequest, TestResponse, default_start};

const PASSWORD: &str = "correct horse battery";
const COUPLE: &str = "/api/v1/couple";
/// Rounds of each race test.
const RACE_ROUNDS: usize = 20;

struct User {
    id: Uuid,
    token: String,
}

async fn user(app: &TestApp, email: &str) -> User {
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
    User { id, token }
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

/// An and Bình, linked through the API.
struct Pair {
    app: TestApp,
    pool: PgPool,
    an: User,
    binh: User,
}

async fn pair(pool: PgPool) -> Pair {
    let app = TestApp::new(pool.clone());
    let an = user(&app, "an@example.com").await;
    let binh = user(&app, "binh@example.com").await;
    app.link(&an.token, &binh.token).await;
    Pair {
        app,
        pool,
        an,
        binh,
    }
}

/// Links `a` and `b` straight in the tables, for the race tests that relink
/// 20 times (the redeem limit is 10 an hour). Returns the couple id.
async fn link_in_db(pool: &PgPool, a: Uuid, b: Uuid, at: DateTime<Utc>) -> Uuid {
    let couple: Uuid =
        sqlx::query_scalar("INSERT INTO couples (linked_at) VALUES ($1) RETURNING id")
            .bind(at)
            .fetch_one(pool)
            .await
            .expect("insert couple");
    sqlx::query(
        "INSERT INTO couple_members (couple_id, user_id) SELECT $1, u FROM unnest($2::uuid[]) AS u",
    )
    .bind(couple)
    .bind(vec![a, b])
    .execute(pool)
    .await
    .expect("insert members");
    couple
}

fn unlink_request(app: &TestApp, token: &str) -> TestRequest {
    app.delete(COUPLE).bearer(token)
}

async fn unlink(app: &TestApp, token: &str) -> TestResponse {
    unlink_request(app, token).send().await
}

async fn unlink_ok(app: &TestApp, token: &str) {
    let res = unlink(app, token).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
}

/// A plan of `mode` by `token`'s user starting `starts_in` after the
/// default start; its id.
fn create_request(app: &TestApp, token: &str, mode: &str, starts_in: Duration) -> TestRequest {
    app.post("/api/v1/date-plans").bearer(token).json(&json!({
        "mode": mode,
        "starts_at": (default_start() + starts_in).to_rfc3339(),
        "outing_budget_vnd": 500000
    }))
}

async fn plan_at(app: &TestApp, token: &str, mode: &str, starts_in: Duration) -> String {
    let res = create_request(app, token, mode, starts_in).send().await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["id"].as_str().expect("id").to_owned()
}

async fn plan(app: &TestApp, token: &str, mode: &str) -> String {
    plan_at(app, token, mode, Duration::days(3)).await
}

/// A visible catalogue place at (10.77, 106.70); its id.
async fn place(pool: &PgPool, name: &str) -> Uuid {
    sqlx::query_scalar::<_, Uuid>(
        r#"INSERT INTO places (name, address, district, lat, lng, price_min_vnd,
                               price_max_vnd, rating_x10, category, search_text)
           VALUES ($1, '1 Pasteur', 'Quận 1', 10.77, 106.70, 100000, 200000, 45, 'cafe', $1)
           RETURNING id"#,
    )
    .bind(name)
    .fetch_one(pool)
    .await
    .expect("insert place")
}

/// Adds a custom place card; panics unless 201. Its id.
async fn card(app: &TestApp, token: &str, plan: &str, name: &str) -> String {
    let res = app
        .post(&format!("/api/v1/date-plans/{plan}/items"))
        .bearer(token)
        .json(&json!({ "custom_name": name, "custom_address": "1 Lê Lợi" }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["id"].as_str().expect("id").to_owned()
}

fn propose_request(app: &TestApp, token: &str, plan: &str, item: &str) -> TestRequest {
    app.post(&format!("/api/v1/date-plans/{plan}/picks"))
        .bearer(token)
        .json(&json!({ "item_id": item }))
}

async fn propose(app: &TestApp, token: &str, plan: &str, item: &str) -> TestResponse {
    propose_request(app, token, plan, item).send().await
}

/// Proposes a card; panics unless 201. The pick id.
async fn pick_id(app: &TestApp, token: &str, plan: &str, item: &str) -> String {
    let res = propose(app, token, plan, item).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["id"].as_str().expect("id").to_owned()
}

fn respond_request(
    app: &TestApp,
    token: &str,
    plan: &str,
    pick: &str,
    accept: bool,
) -> TestRequest {
    app.post(&format!("/api/v1/date-plans/{plan}/picks/{pick}/respond"))
        .bearer(token)
        .json(&json!({ "accept": accept }))
}

async fn respond(app: &TestApp, token: &str, plan: &str, pick: &str, accept: bool) -> TestResponse {
    respond_request(app, token, plan, pick, accept).send().await
}

async fn set_location(app: &TestApp, token: &str, plan: &str) {
    let res = app
        .put(&format!("/api/v1/date-plans/{plan}/my-location"))
        .bearer(token)
        .json(&json!({ "lat": 10.77, "lng": 106.70 }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
}

async fn get_plan(app: &TestApp, token: &str, plan: &str) -> TestResponse {
    app.get(&format!("/api/v1/date-plans/{plan}"))
        .bearer(token)
        .send()
        .await
}

/// `GET /api/v1/date-plans/{id}`; panics unless 200.
async fn detail(app: &TestApp, token: &str, plan: &str) -> Value {
    let res = get_plan(app, token, plan).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res.body
}

async fn suggestions(app: &TestApp, token: &str, plan: &str) -> TestResponse {
    app.get(&format!("/api/v1/date-plans/{plan}/suggestions"))
        .bearer(token)
        .send()
        .await
}

/// The plan ids of `GET /api/v1/date-plans?scope=...`; panics unless 200.
async fn listed(app: &TestApp, token: &str, scope: &str) -> Vec<String> {
    let res = app
        .get(&format!("/api/v1/date-plans?scope={scope}"))
        .bearer(token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let mut ids: Vec<String> = res.body["items"]
        .as_array()
        .unwrap_or_else(|| panic!("no items: {}", res.text))
        .iter()
        .map(|item| item["id"].as_str().expect("id").to_owned())
        .collect();
    ids.sort();
    ids
}

fn sorted(ids: &[&String]) -> Vec<String> {
    let mut ids: Vec<String> = ids.iter().map(|id| (*id).clone()).collect();
    ids.sort();
    ids
}

fn assert_error(res: &TestResponse, status: StatusCode, code: &str, what: &str) {
    assert_eq!(res.status, status, "{what}: {}", res.text);
    assert_eq!(res.body["error"]["code"], code, "{what}: {}", res.text);
}

/// `(status, cancel_reason, cancelled_at)` of a plan, read from the table.
async fn stored_status(
    pool: &PgPool,
    plan: &str,
) -> (String, Option<String>, Option<DateTime<Utc>>) {
    sqlx::query_as("SELECT status, cancel_reason, cancelled_at FROM date_plans WHERE id = $1::uuid")
        .bind(plan)
        .fetch_one(pool)
        .await
        .expect("read plan")
}

async fn location_rows(pool: &PgPool, plan: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM date_plan_locations WHERE plan_id = $1::uuid")
        .bind(plan)
        .fetch_one(pool)
        .await
        .expect("count locations")
}

async fn pending_picks(pool: &PgPool, plan: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM date_plan_picks WHERE plan_id = $1::uuid AND status = 'pending'",
    )
    .bind(plan)
    .fetch_one(pool)
    .await
    .expect("count pending picks")
}

/// Active plans starting after `now` whose couple has ended: must always
/// be zero (P41).
async fn upcoming_plans_of_split_couples(pool: &PgPool, now: DateTime<Utc>) -> i64 {
    sqlx::query_scalar(
        r#"SELECT count(*) FROM date_plans p JOIN couples c ON c.id = p.couple_id
           WHERE c.unlinked_at IS NOT NULL AND p.status = 'active' AND p.starts_at > $1"#,
    )
    .bind(now)
    .fetch_one(pool)
    .await
    .expect("count plans of split couples")
}

// ------------------------------------------------------------ cancelling

#[sqlx::test]
async fn unlink_cancels_upcoming_together_and_surprise_plans_of_that_couple(pool: PgPool) {
    let p = pair(pool).await;
    let together = plan(&p.app, &p.an.token, "together").await;
    let ans_surprise = plan(&p.app, &p.an.token, "surprise").await;
    let binhs_surprise = plan(&p.app, &p.binh.token, "surprise").await;

    // Bình unlinks: An is offline and finds out later.
    unlink_ok(&p.app, &p.binh.token).await;
    let now = p.app.clock.now();

    for plan in [&together, &ans_surprise, &binhs_surprise] {
        let (status, reason, cancelled_at) = stored_status(&p.pool, plan).await;
        assert_eq!(status, "cancelled", "{plan}");
        assert_eq!(reason.as_deref(), Some("unlinked"), "{plan}");
        assert_eq!(cancelled_at, Some(now), "{plan}");
    }
    // Both still see the together plan, as cancelled history.
    for token in [&p.an.token, &p.binh.token] {
        let view = detail(&p.app, token, &together).await;
        assert_eq!(view["status"], "cancelled", "{view}");
        assert_eq!(view["cancel_reason"], "unlinked", "{view}");
    }
    // A surprise plan stays private to its creator, cancelled or not.
    let view = detail(&p.app, &p.an.token, &ans_surprise).await;
    assert_eq!(view["status"], "cancelled", "{view}");
    assert_eq!(view["cancel_reason"], "unlinked", "{view}");
    let res = get_plan(&p.app, &p.binh.token, &ans_surprise).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.text);
    let res = get_plan(&p.app, &p.an.token, &binhs_surprise).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.text);

    // Nothing is upcoming any more; history keeps each person's plans.
    for token in [&p.an.token, &p.binh.token] {
        assert!(listed(&p.app, token, "upcoming").await.is_empty());
    }
    assert_eq!(
        listed(&p.app, &p.an.token, "past").await,
        sorted(&[&together, &ans_surprise])
    );
    assert_eq!(
        listed(&p.app, &p.binh.token, "past").await,
        sorted(&[&together, &binhs_surprise])
    );
    // Writes on a cancelled plan are closed.
    let res = p
        .app
        .patch(&format!("/api/v1/date-plans/{together}"))
        .bearer(&p.an.token)
        .json(&json!({ "outing_budget_vnd": 600000 }))
        .send()
        .await;
    assert_error(
        &res,
        StatusCode::CONFLICT,
        "plan_closed",
        "edit after unlink",
    );
}

#[sqlx::test]
async fn unlink_keeps_past_plans_as_history_for_both(pool: PgPool) {
    let p = pair(pool).await;
    let cafe = place(&p.pool, "Cà phê Mây").await;
    // Starts in one hour; Bình confirms An's card before it starts.
    let past = plan_at(&p.app, &p.an.token, "together", Duration::hours(1)).await;
    let item = p
        .app
        .post(&format!("/api/v1/date-plans/{past}/items"))
        .bearer(&p.an.token)
        .json(&json!({ "place_id": cafe }))
        .send()
        .await;
    assert_eq!(item.status, StatusCode::CREATED, "{}", item.text);
    let item = item.body["id"].as_str().expect("id").to_owned();
    let pick = pick_id(&p.app, &p.an.token, &past, &item).await;
    let res = respond(&p.app, &p.binh.token, &past, &pick, true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let past_surprise = plan_at(&p.app, &p.an.token, "surprise", Duration::hours(1)).await;
    let upcoming = plan(&p.app, &p.an.token, "together").await;

    // The date has happened; then they split.
    p.app.clock.advance(Duration::hours(2));
    let an = sign_in(&p.app, "an@example.com").await;
    let binh = sign_in(&p.app, "binh@example.com").await;
    unlink_ok(&p.app, &an).await;

    for plan in [&past, &past_surprise] {
        let (status, reason, cancelled_at) = stored_status(&p.pool, plan).await;
        assert_eq!(
            (status.as_str(), reason, cancelled_at),
            ("active", None, None),
            "{plan}"
        );
    }
    for token in [&an, &binh] {
        let view = detail(&p.app, token, &past).await;
        assert_eq!(view["status"], "active", "{view}");
        assert_eq!(view["cancel_reason"], Value::Null, "{view}");
        assert_eq!(view["confirmed_item_id"], item.as_str(), "{view}");
        let listed_past = listed(&p.app, token, "past").await;
        assert!(listed_past.contains(&past), "{listed_past:?}");
        assert!(listed_past.contains(&upcoming), "{listed_past:?}");
    }
    let (status, reason, _) = stored_status(&p.pool, &upcoming).await;
    assert_eq!(
        (status.as_str(), reason.as_deref()),
        ("cancelled", Some("unlinked"))
    );
}

#[sqlx::test]
async fn unlink_cancels_pending_pick_and_deletes_locations(pool: PgPool) {
    let p = pair(pool).await;
    let plan = plan(&p.app, &p.an.token, "together").await;
    set_location(&p.app, &p.an.token, &plan).await;
    set_location(&p.app, &p.binh.token, &plan).await;
    let item = card(&p.app, &p.an.token, &plan, "Quán An").await;
    let pick = pick_id(&p.app, &p.an.token, &plan, &item).await;
    // A surprise plan of the couple with a location, too.
    let surprise = plan_at(&p.app, &p.binh.token, "surprise", Duration::days(2)).await;
    set_location(&p.app, &p.binh.token, &surprise).await;
    assert_eq!(location_rows(&p.pool, &plan).await, 2);

    unlink_ok(&p.app, &p.an.token).await;
    let now = p.app.clock.now();

    let (status, resolved_at): (String, Option<DateTime<Utc>>) =
        sqlx::query_as("SELECT status, resolved_at FROM date_plan_picks WHERE id = $1::uuid")
            .bind(&pick)
            .fetch_one(&p.pool)
            .await
            .expect("read pick");
    assert_eq!((status.as_str(), resolved_at), ("cancelled", Some(now)));
    assert_eq!(pending_picks(&p.pool, &plan).await, 0);
    assert_eq!(location_rows(&p.pool, &plan).await, 0);
    assert_eq!(location_rows(&p.pool, &surprise).await, 0);
    for token in [&p.an.token, &p.binh.token] {
        let view = detail(&p.app, token, &plan).await;
        assert_eq!(view["pending_pick"], Value::Null, "{view}");
        assert_eq!(view["my_location_set"], false, "{view}");
        assert_eq!(view["partner_location_set"], false, "{view}");
    }
    // The old pick can no longer be answered; Bình still sees the plan
    // (P31), so the answer is "closed", not "not found".
    let res = respond(&p.app, &p.binh.token, &plan, &pick, true).await;
    assert_error(&res, StatusCode::CONFLICT, "plan_closed", "old pick");
    assert_eq!(stored_status(&p.pool, &plan).await.0, "cancelled");
}

#[sqlx::test]
async fn suggestions_after_unlink_are_plan_closed_for_both(pool: PgPool) {
    let p = pair(pool).await;
    place(&p.pool, "Cà phê Mây").await;
    let plan = plan(&p.app, &p.an.token, "together").await;
    set_location(&p.app, &p.an.token, &plan).await;
    set_location(&p.app, &p.binh.token, &plan).await;
    for token in [&p.an.token, &p.binh.token] {
        let res = suggestions(&p.app, token, &plan).await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    }

    unlink_ok(&p.app, &p.binh.token).await;

    // Before Task 8 the plan stayed active, so both still got places around
    // the other's old location.
    for token in [&p.an.token, &p.binh.token] {
        let res = suggestions(&p.app, token, &plan).await;
        assert_error(&res, StatusCode::CONFLICT, "plan_closed", "suggestions");
    }
}

#[sqlx::test]
async fn unlink_does_not_touch_other_couples_or_single_surprise_plans(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = user(&app, "an@example.com").await;
    let binh = user(&app, "binh@example.com").await;
    let chi = user(&app, "chi@example.com").await;
    let dung = user(&app, "dung@example.com").await;
    let em = user(&app, "em@example.com").await;
    // An's surprise plan from before the link has no couple.
    let ans_single = plan(&app, &an.token, "surprise").await;
    app.link(&an.token, &binh.token).await;
    app.link(&chi.token, &dung.token).await;
    let ours = plan(&app, &an.token, "together").await;
    let theirs = plan(&app, &chi.token, "together").await;
    let chis_surprise = plan(&app, &chi.token, "surprise").await;
    let ems_single = plan(&app, &em.token, "surprise").await;
    for (token, plan) in [
        (&an.token, &ans_single),
        (&chi.token, &theirs),
        (&chi.token, &chis_surprise),
        (&em.token, &ems_single),
    ] {
        set_location(&app, token, plan).await;
    }

    unlink_ok(&app, &an.token).await;

    assert_eq!(stored_status(&pool, &ours).await.0, "cancelled");
    for plan in [&ans_single, &theirs, &chis_surprise, &ems_single] {
        let (status, reason, cancelled_at) = stored_status(&pool, plan).await;
        assert_eq!(
            (status.as_str(), reason, cancelled_at),
            ("active", None, None),
            "{plan}"
        );
        assert_eq!(location_rows(&pool, plan).await, 1, "{plan}");
    }
    assert_eq!(listed(&app, &an.token, "upcoming").await, [ans_single]);
    assert_eq!(
        listed(&app, &chi.token, "upcoming").await,
        sorted(&[&theirs, &chis_surprise])
    );
    assert_eq!(listed(&app, &dung.token, "upcoming").await, [theirs]);
    assert_eq!(listed(&app, &em.token, "upcoming").await, [ems_single]);
}

// ------------------------------------------------------------------ races

/// How long `wait_for_lock_waiters` waits before failing the test.
const LOCK_WAIT_TIMEOUT: StdDuration = StdDuration::from_secs(10);

/// Waits until at least `n` other backends of this test database wait on a
/// lock. Polls `pg_stat_activity` instead of sleeping blindly (same helper
/// as `couples_link.rs`).
async fn wait_for_lock_waiters(pool: &PgPool, n: i64) {
    let deadline = tokio::time::Instant::now() + LOCK_WAIT_TIMEOUT;
    loop {
        let waiting = sqlx::query_scalar::<_, i64>(
            r#"SELECT count(*) FROM pg_stat_activity
               WHERE datname = current_database()
                 AND pid <> pg_backend_pid()
                 AND wait_event_type = 'Lock'"#,
        )
        .fetch_one(pool)
        .await
        .expect("read pg_stat_activity");
        if waiting >= n {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "expected {n} backends waiting on a lock, saw {waiting}"
        );
        tokio::time::sleep(StdDuration::from_millis(10)).await;
    }
}

/// Which request of a race queues first on the couple row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum First {
    Unlink,
    Other,
}

impl First {
    /// Rounds alternate, so both orders are tested equally.
    fn of_round(round: usize) -> Self {
        if round.is_multiple_of(2) {
            Self::Unlink
        } else {
            Self::Other
        }
    }
}

/// Runs `unlink` and `other` so that they really overlap. A gate transaction
/// holds couple `couple` (`FOR UPDATE`); the request named by `first` is
/// sent and seen blocked on that row, then the other one is sent and seen
/// blocked too, and only then is the gate released. Both requests take the
/// couple row first (P41: the unlink updates it, every plan write takes
/// `FOR SHARE`), and PostgreSQL lets the first waiter on a row go first, so
/// `first` decides which commits first while the other is still waiting.
/// Returns `(unlink response, other response)`.
async fn gated_race(
    pool: &PgPool,
    couple: Uuid,
    first: First,
    unlink: TestRequest,
    other: TestRequest,
) -> (TestResponse, TestResponse) {
    let mut gate = pool.begin().await.expect("begin gate");
    sqlx::query("SELECT 1 FROM couples WHERE id = $1 FOR UPDATE")
        .bind(couple)
        .execute(&mut *gate)
        .await
        .expect("lock couple");
    let (leader, follower) = match first {
        First::Unlink => (unlink, other),
        First::Other => (other, unlink),
    };
    let leader = tokio::spawn(leader.send());
    wait_for_lock_waiters(pool, 1).await;
    let follower = tokio::spawn(follower.send());
    wait_for_lock_waiters(pool, 2).await;
    gate.commit().await.expect("release gate");
    let leader = leader.await.expect("leader task runs");
    let follower = follower.await.expect("follower task runs");
    match first {
        First::Unlink => (leader, follower),
        First::Other => (follower, leader),
    }
}

/// Outcomes of a race test: `(first, status of the other request)` → rounds.
type Outcomes = BTreeMap<(String, u16), usize>;

fn record(outcomes: &mut Outcomes, first: First, other: &TestResponse) {
    *outcomes
        .entry((format!("{first:?}"), other.status.as_u16()))
        .or_default() += 1;
}

/// Each order ran half of the rounds and always gave its own outcome.
fn assert_outcomes(outcomes: &Outcomes, other_first_status: u16, unlink_first_status: u16) {
    let half = RACE_ROUNDS / 2;
    let expected: Outcomes = [
        (("Other".to_owned(), other_first_status), half),
        (("Unlink".to_owned(), unlink_first_status), half),
    ]
    .into_iter()
    .collect();
    assert_eq!(outcomes, &expected);
}

#[sqlx::test]
async fn unlink_racing_accept_never_deadlocks_or_leaves_confirmed_upcoming_plan(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = user(&app, "an@example.com").await;
    let binh = user(&app, "binh@example.com").await;
    let now = app.clock.now();
    let mut outcomes = Outcomes::new();

    for round in 0..RACE_ROUNDS {
        let couple = link_in_db(&pool, an.id, binh.id, now).await;
        let plan = plan(&app, &an.token, "together").await;
        let item = card(&app, &an.token, &plan, "Quán An").await;
        let pick = pick_id(&app, &an.token, &plan, &item).await;
        let first = First::of_round(round);

        let (unlinked, answered) = gated_race(
            &pool,
            couple,
            first,
            unlink_request(&app, &an.token),
            respond_request(&app, &binh.token, &plan, &pick, true),
        )
        .await;

        // Never a 500: a deadlock would abort one side with 40P01.
        assert_eq!(
            unlinked.status,
            StatusCode::NO_CONTENT,
            "round {round}: {}",
            unlinked.text
        );
        match first {
            // The accept committed first; the unlink then cancelled the
            // confirmed plan.
            First::Other => {
                assert_eq!(
                    answered.status,
                    StatusCode::OK,
                    "round {round}: {}",
                    answered.text
                );
            }
            // The unlink committed first. Bình still sees the together plan
            // (P31), so the answer is "closed", never "not found".
            First::Unlink => {
                assert_error(
                    &answered,
                    StatusCode::CONFLICT,
                    "plan_closed",
                    "late accept",
                );
            }
        }
        record(&mut outcomes, first, &answered);
        let (status, reason, _) = stored_status(&pool, &plan).await;
        assert_eq!(
            (status.as_str(), reason.as_deref()),
            ("cancelled", Some("unlinked")),
            "round {round}"
        );
        assert_eq!(pending_picks(&pool, &plan).await, 0, "round {round}");
        assert_eq!(upcoming_plans_of_split_couples(&pool, now).await, 0);
    }
    assert_outcomes(&outcomes, 200, 409);
}

#[sqlx::test]
async fn unlink_racing_propose_never_deadlocks(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = user(&app, "an@example.com").await;
    let binh = user(&app, "binh@example.com").await;
    let now = app.clock.now();
    let mut outcomes = Outcomes::new();

    for round in 0..RACE_ROUNDS {
        let couple = link_in_db(&pool, an.id, binh.id, now).await;
        let plan = plan(&app, &an.token, "together").await;
        let item = card(&app, &an.token, &plan, "Quán An").await;
        let first = First::of_round(round);

        let (unlinked, proposed) = gated_race(
            &pool,
            couple,
            first,
            unlink_request(&app, &an.token),
            propose_request(&app, &binh.token, &plan, &item),
        )
        .await;

        assert_eq!(
            unlinked.status,
            StatusCode::NO_CONTENT,
            "round {round}: {}",
            unlinked.text
        );
        match first {
            // The pick was created, then cancelled by the unlink.
            First::Other => {
                assert_eq!(
                    proposed.status,
                    StatusCode::CREATED,
                    "round {round}: {}",
                    proposed.text
                );
            }
            First::Unlink => {
                assert_error(&proposed, StatusCode::CONFLICT, "plan_closed", "late pick");
            }
        }
        record(&mut outcomes, first, &proposed);
        assert_eq!(pending_picks(&pool, &plan).await, 0, "round {round}");
        let (status, reason, _) = stored_status(&pool, &plan).await;
        assert_eq!(
            (status.as_str(), reason.as_deref()),
            ("cancelled", Some("unlinked")),
            "round {round}"
        );
        assert_eq!(upcoming_plans_of_split_couples(&pool, now).await, 0);
    }
    assert_outcomes(&outcomes, 201, 409);
}

#[sqlx::test]
async fn unlink_racing_create_together_plan_never_leaves_an_upcoming_plan(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = user(&app, "an@example.com").await;
    let binh = user(&app, "binh@example.com").await;
    let now = app.clock.now();
    let mut outcomes = Outcomes::new();

    for round in 0..RACE_ROUNDS {
        let couple = link_in_db(&pool, an.id, binh.id, now).await;
        let first = First::of_round(round);

        let (unlinked, created) = gated_race(
            &pool,
            couple,
            first,
            unlink_request(&app, &an.token),
            create_request(&app, &binh.token, "together", Duration::days(3)),
        )
        .await;

        assert_eq!(
            unlinked.status,
            StatusCode::NO_CONTENT,
            "round {round}: {}",
            unlinked.text
        );
        let plans_of_couple: Vec<(String, Option<String>)> =
            sqlx::query_as("SELECT status, cancel_reason FROM date_plans WHERE couple_id = $1")
                .bind(couple)
                .fetch_all(&pool)
                .await
                .expect("read plans of the couple");
        match first {
            // The plan was created while linked, then cancelled by the
            // unlink.
            First::Other => {
                assert_eq!(
                    created.status,
                    StatusCode::CREATED,
                    "round {round}: {}",
                    created.text
                );
                assert_eq!(
                    plans_of_couple,
                    [("cancelled".to_owned(), Some("unlinked".to_owned()))],
                    "round {round}"
                );
            }
            // The couple had ended: nothing was created.
            First::Unlink => {
                assert_error(&created, StatusCode::CONFLICT, "not_linked", "late create");
                assert!(
                    plans_of_couple.is_empty(),
                    "round {round}: {plans_of_couple:?}"
                );
            }
        }
        record(&mut outcomes, first, &created);
        assert_eq!(upcoming_plans_of_split_couples(&pool, now).await, 0);
    }
    assert_outcomes(&outcomes, 201, 409);
}

// --------------------------------------------------------------- relinking

#[sqlx::test]
async fn relinked_couple_does_not_see_old_couples_cancelled_plans_as_upcoming(pool: PgPool) {
    let p = pair(pool).await;
    let old = plan(&p.app, &p.an.token, "together").await;
    unlink_ok(&p.app, &p.an.token).await;
    p.app.link(&p.binh.token, &p.an.token).await;

    for token in [&p.an.token, &p.binh.token] {
        assert!(listed(&p.app, token, "upcoming").await.is_empty());
        assert_eq!(
            listed(&p.app, token, "past").await,
            std::slice::from_ref(&old)
        );
        let view = detail(&p.app, token, &old).await;
        assert_eq!(view["status"], "cancelled", "{view}");
        assert_eq!(view["cancel_reason"], "unlinked", "{view}");
    }
    // The old plan stays closed for the new couple.
    let res = p
        .app
        .post(&format!("/api/v1/date-plans/{old}/items"))
        .bearer(&p.binh.token)
        .json(&json!({ "quick_code": "looks_good" }))
        .send()
        .await;
    assert_error(&res, StatusCode::CONFLICT, "plan_closed", "old plan chat");

    // A new plan of the new couple is upcoming for both.
    let new = plan(&p.app, &p.binh.token, "together").await;
    for token in [&p.an.token, &p.binh.token] {
        assert_eq!(
            listed(&p.app, token, "upcoming").await,
            std::slice::from_ref(&new)
        );
    }
}

// ------------------------------------------------------------------ sweep

#[sqlx::test]
async fn stale_location_sweep_removes_past_plan_locations(pool: PgPool) {
    let p = pair(pool).await;
    let soon = plan_at(&p.app, &p.an.token, "together", Duration::hours(1)).await;
    let later = plan(&p.app, &p.an.token, "together").await;
    for plan in [&soon, &later] {
        set_location(&p.app, &p.an.token, plan).await;
        set_location(&p.app, &p.binh.token, plan).await;
    }
    // `soon` has started; nobody opens it again.
    p.app.clock.advance(Duration::hours(2));

    let clock: Arc<dyn Clock> = p.app.clock.clone();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let sweep = tokio::spawn(run_location_sweep(
        PgDatePlanRepository::new(p.pool.clone()),
        clock,
        StdDuration::from_secs(3600),
        async move {
            let _ = stopped.await;
        },
    ));

    // The first sweep runs at once, without waiting an hour.
    let deadline = tokio::time::Instant::now() + StdDuration::from_secs(10);
    while location_rows(&p.pool, &soon).await > 0 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the first sweep did not run"
        );
        tokio::time::sleep(StdDuration::from_millis(20)).await;
    }
    assert_eq!(
        location_rows(&p.pool, &later).await,
        2,
        "upcoming plan kept"
    );

    // It stops when the server shuts down.
    stop.send(()).expect("sweep still running");
    tokio::time::timeout(StdDuration::from_secs(10), sweep)
        .await
        .expect("sweep stops on shutdown")
        .expect("sweep task does not panic");
    assert_eq!(location_rows(&p.pool, &later).await, 2);
}
