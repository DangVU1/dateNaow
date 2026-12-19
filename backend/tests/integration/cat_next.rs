//! `POST /api/v1/cat/next` (plan 4 Task 7, P50, P51, P53, P57; Review
//! Focus 2 and 5): when the cat reminds of a calendar occasion and when it
//! suggests a gift for a date plan, one bubble per call.
//!
//! Every test moves the `TestApp` clock with `FakeClock::set` to each
//! milestone, in Vietnam time, and signs requests with an access token
//! issued at that instant (tokens last 15 minutes). Plan windows and
//! moments come from the crate's own `appearance_windows` and
//! `window_moment`, so the tests aim at the real schedule of each plan and
//! user.

use std::collections::BTreeMap;
use std::time::Duration as StdDuration;

use axum::http::{StatusCode, header};
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, Utc};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::gifts::domain::Window;
use datenaow::modules::gifts::domain::services::cat_timing::{appearance_windows, window_moment};
use datenaow::shared::actor::Role;
use datenaow::shared::clock::Clock;
use datenaow::shared::time::{VN_OFFSET, vn_today};

use crate::common::ws::{open, spawn_server};
use crate::common::{TestApp, TestResponse};

const PASSWORD: &str = "correct horse battery";
const CAT: &str = "/api/v1/cat/next";
const CANARY_WISH: &str = "CANARYGIFTWISH rất muốn nến thơm 300k";
const VALENTINE: &str = "valentine-2027-02-14";
/// Thirty days after the `TestApp` clock's start (2026-11-25T09:00:00Z):
/// three windows of ten days each.
const PLAN_START: &str = "2026-12-25T09:00:00Z";

/// A registered user. Tokens are issued on demand at the clock's instant.
#[derive(Clone, Copy)]
struct User {
    id: Uuid,
}

async fn register(app: &TestApp, email: &str) -> User {
    let res = app.register(email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    User {
        id: res.body["user"]["id"]
            .as_str()
            .expect("user id")
            .parse()
            .expect("uuid"),
    }
}

/// An access token for `user`, valid at the clock's current instant.
fn token(app: &TestApp, user: &User) -> String {
    app.state
        .jwt
        .issue(user.id, Role::User, app.clock.now())
        .expect("issue token")
}

async fn link(app: &TestApp, a: &User, b: &User) {
    app.link(&token(app, a), &token(app, b)).await;
}

/// `date` (YYYY-MM-DD) at `time` (HH:MM:SS) in Vietnam.
fn vn(date: &str, time: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(&format!("{date}T{time}+07:00"))
        .expect("valid timestamp")
        .with_timezone(&Utc)
}

/// Moves the clock to noon of `date` in Vietnam.
fn set_day(app: &TestApp, date: &str) {
    app.clock.set(vn(date, "12:00:00"));
}

fn utc(rfc3339: &str) -> DateTime<Utc> {
    rfc3339.parse().expect("valid timestamp")
}

/// When a window whose moment is `moment` shows: at the moment, or at the
/// next Vietnam midnight when the last appearance (`last`) was that same
/// Vietnam day (at most once a day, P51).
fn shows_at(moment: DateTime<Utc>, last: DateTime<Utc>) -> DateTime<Utc> {
    if vn_today(moment) == vn_today(last) {
        next_vn_midnight(moment)
    } else {
        moment
    }
}

/// Midnight (Vietnam) of the Vietnam day after the one of `at`.
fn next_vn_midnight(at: DateTime<Utc>) -> DateTime<Utc> {
    let day = vn_today(at).succ_opt().expect("a next day");
    day.and_time(NaiveTime::MIN)
        .and_local_timezone(VN_OFFSET)
        .single()
        .expect("fixed offset")
        .with_timezone(&Utc)
}

async fn send(app: &TestApp, user: &User, method: &str, path: &str, body: Value) -> TestResponse {
    let req = match method {
        "POST" => app.post(path),
        "PUT" => app.put(path),
        "PATCH" => app.patch(path),
        "DELETE" => app.delete(path),
        other => panic!("unexpected method {other}"),
    };
    req.bearer(&token(app, user)).json(&body).send().await
}

async fn expect(app: &TestApp, user: &User, method: &str, path: &str, body: Value, status: u16) {
    let res = send(app, user, method, path, body).await;
    assert_eq!(res.status.as_u16(), status, "{method} {path}: {}", res.text);
}

async fn note(app: &TestApp, user: &User, body: &str) {
    expect(
        app,
        user,
        "POST",
        "/api/v1/partner-notes",
        json!({ "body": body }),
        201,
    )
    .await;
}

async fn birthday(app: &TestApp, user: &User, day: u32, month: u32) {
    expect(
        app,
        user,
        "PUT",
        "/api/v1/partner-notes/birthday",
        json!({ "day": day, "month": month }),
        200,
    )
    .await;
}

async fn gender(app: &TestApp, user: &User, gender: &str) {
    expect(
        app,
        user,
        "PATCH",
        "/api/v1/me",
        json!({ "gender": gender }),
        200,
    )
    .await;
}

async fn wish(app: &TestApp, user: &User, body: &str) -> String {
    let res = send(app, user, "POST", "/api/v1/wishes", json!({ "body": body })).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["id"].as_str().expect("id").to_owned()
}

async fn set_budget(app: &TestApp, user: &User, occasion: &str, amount: i64) {
    expect(
        app,
        user,
        "PUT",
        "/api/v1/gifts/budget",
        json!({ "occasion": occasion, "amount_vnd": amount }),
        200,
    )
    .await;
}

async fn answer(app: &TestApp, user: &User, occasion: &str, answer: &str) {
    expect(
        app,
        user,
        "POST",
        "/api/v1/gifts/answer",
        json!({ "occasion": occasion, "answer": answer }),
        204,
    )
    .await;
}

/// A plan of `user` (`together` or `surprise`), with an optional gift
/// budget of the creator.
async fn plan(
    app: &TestApp,
    user: &User,
    mode: &str,
    starts_at: DateTime<Utc>,
    gift: Option<i64>,
) -> String {
    let mut body = json!({
        "mode": mode,
        "starts_at": starts_at,
        "outing_budget_vnd": 500_000
    });
    if mode == "surprise" {
        body["partner_area"] = json!("Quận 1");
    }
    if let Some(gift) = gift {
        body["gift_budget_vnd"] = json!(gift);
    }
    let res = send(app, user, "POST", "/api/v1/date-plans", body).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["id"].as_str().expect("id").to_owned()
}

/// A visible catalogue idea that fits any budget from 400 000 VND.
async fn idea(pool: &PgPool) {
    sqlx::query(
        r#"INSERT INTO gift_ideas
             (name, gift_type, price_min_vnd, price_max_vnd, tags, occasions, search_text)
           VALUES ('Hộp quà nhỏ', NULL, 200000, 400000, '{}', '{}', 'hop qua nho')"#,
    )
    .execute(pool)
    .await
    .expect("insert idea");
}

/// The plan's three windows and `user`'s moment in each (P51).
async fn schedule(pool: &PgPool, plan_id: &str, user: &User) -> ([Window; 3], [DateTime<Utc>; 3]) {
    let plan_uuid: Uuid = plan_id.parse().expect("uuid");
    let (created_at, starts_at): (DateTime<Utc>, DateTime<Utc>) =
        sqlx::query_as("SELECT created_at, starts_at FROM date_plans WHERE id = $1")
            .bind(plan_uuid)
            .fetch_one(pool)
            .await
            .expect("read plan");
    let windows = appearance_windows(created_at, starts_at);
    let moments =
        [0u8, 1, 2].map(|i| window_moment(&windows[usize::from(i)], plan_uuid, user.id, i));
    (windows, moments)
}

async fn cat(app: &TestApp, user: &User, body: Value) -> TestResponse {
    app.post(CAT)
        .bearer(&token(app, user))
        .json(&body)
        .send()
        .await
}

/// The bubble of a 200 answer (`Value::Null` for none).
async fn bubble(app: &TestApp, user: &User, body: Value) -> Value {
    let res = cat(app, user, body.clone()).await;
    assert_eq!(res.status, StatusCode::OK, "{body}: {}", res.text);
    assert_eq!(
        res.body
            .as_object()
            .map(|o| o.keys().cloned().collect::<Vec<_>>()),
        Some(vec!["bubble".to_owned()]),
        "{}",
        res.text
    );
    res.body["bubble"].clone()
}

async fn home(app: &TestApp, user: &User) -> Value {
    bubble(app, user, json!({ "context": "home" })).await
}

async fn on_plan(app: &TestApp, user: &User, plan_id: &str) -> Value {
    bubble(
        app,
        user,
        json!({ "context": "date_plan", "plan_id": plan_id }),
    )
    .await
}

fn holiday(key: &str, code: &str, date: &str) -> Value {
    json!({ "key": key, "kind": "holiday", "holiday": code, "date": date, "plan_id": null })
}

fn calendar(key: &str, kind: &str, date: &str) -> Value {
    json!({ "key": key, "kind": kind, "holiday": null, "date": date, "plan_id": null })
}

fn plan_occasion(plan_id: &str) -> Value {
    json!({
        "key": format!("plan-{plan_id}"),
        "kind": "date_plan",
        "holiday": null,
        "date": null,
        "plan_id": plan_id
    })
}

fn early(occasion: Value, days_left: u32) -> Value {
    json!({
        "kind": "reminder",
        "stage": "early",
        "prepared": false,
        "has_plan": false,
        "days_left": days_left,
        "occasion": occasion
    })
}

/// A late reminder without a plan on the day: `prepared` only by the
/// caller's budget for the occasion.
fn late(occasion: Value, prepared: bool, days_left: u32) -> Value {
    json!({
        "kind": "reminder",
        "stage": "late",
        "prepared": prepared,
        "has_plan": false,
        "days_left": days_left,
        "occasion": occasion
    })
}

/// A late reminder with a plan the caller sees on the day (P50: "bạn đã
/// sẵn sàng cho buổi date chưa?").
fn late_with_plan(occasion: Value, days_left: u32) -> Value {
    json!({
        "kind": "reminder",
        "stage": "late",
        "prepared": true,
        "has_plan": true,
        "days_left": days_left,
        "occasion": occasion
    })
}

/// The first appearance of a plan without the user's gift budget (P53).
fn asks_budget(plan_id: &str) -> Value {
    json!({
        "kind": "gift",
        "occasion": plan_occasion(plan_id),
        "budget_required": true,
        "suggestion": null
    })
}

fn valentine() -> Value {
    holiday(VALENTINE, "valentine", "2027-02-14")
}

fn assert_error(res: &TestResponse, status: StatusCode, code: &str) {
    assert_eq!(res.status, status, "{}", res.text);
    assert_eq!(res.body["error"]["code"], code, "{}", res.text);
}

#[sqlx::test]
async fn valentine_reminders_follow_every_milestone(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    link(&app, &an, &binh).await;

    for (day, expected) in [
        ("2027-02-06", Value::Null),                 // T-8
        ("2027-02-07", early(valentine(), 7)),       // T-7: the first call
        ("2027-02-07", Value::Null),                 // the same day again
        ("2027-02-08", Value::Null),                 // T-6: already reminded
        ("2027-02-10", Value::Null),                 // T-4
        ("2027-02-11", late(valentine(), false, 3)), // T-3
        ("2027-02-12", Value::Null),                 // T-2
        ("2027-02-13", Value::Null),                 // T-1
        ("2027-02-14", Value::Null),                 // T: never on the day
        ("2027-02-15", Value::Null),                 // T+1
    ] {
        set_day(&app, day);
        assert_eq!(home(&app, &an).await, expected, "An on {day}");
    }

    // Bình has his own schedule: opening the app first at T-2, he gets the
    // late reminder with the real count.
    set_day(&app, "2027-02-12");
    assert_eq!(home(&app, &binh).await, late(valentine(), false, 2));
    assert_eq!(home(&app, &binh).await, Value::Null);
}

#[sqlx::test]
async fn reminder_days_left_is_the_real_count_when_first_opened_at_t_minus_5(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    link(&app, &an, &binh).await;
    set_day(&app, "2027-02-09");
    assert_eq!(home(&app, &an).await, early(valentine(), 5));
}

#[sqlx::test]
async fn dismiss_stops_all_reminders_for_that_occasion_only(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    link(&app, &an, &binh).await;

    set_day(&app, "2027-02-09");
    assert_eq!(home(&app, &an).await, early(valentine(), 5));
    answer(&app, &an, VALENTINE, "dismiss").await;
    for day in ["2027-02-11", "2027-02-12", "2027-02-13"] {
        set_day(&app, day);
        assert_eq!(home(&app, &an).await, Value::Null, "An on {day}");
    }
    // Bình's reminders are his own.
    set_day(&app, "2027-02-11");
    assert_eq!(home(&app, &binh).await, late(valentine(), false, 3));

    // Other occasions still remind An: on 7/3, the late one of 8/3 first,
    // then the early one of 14/3, then nothing.
    set_day(&app, "2027-03-07");
    assert_eq!(
        home(&app, &an).await,
        late(
            holiday("womens_day-2027-03-08", "womens_day", "2027-03-08"),
            false,
            1
        )
    );
    assert_eq!(
        home(&app, &an).await,
        early(
            holiday(
                "white_valentine-2027-03-14",
                "white_valentine",
                "2027-03-14"
            ),
            7
        )
    );
    assert_eq!(home(&app, &an).await, Value::Null);
}

#[sqlx::test]
async fn creating_a_plan_on_the_day_makes_late_reminder_say_ready(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    link(&app, &an, &binh).await;

    set_day(&app, "2027-02-09");
    assert_eq!(home(&app, &an).await, early(valentine(), 5));
    plan(&app, &an, "together", vn("2027-02-14", "19:00:00"), None).await;
    set_day(&app, "2027-02-12");
    assert_eq!(home(&app, &an).await, late_with_plan(valentine(), 2));
    // Bình sees the together plan: prepared by it too.
    assert_eq!(home(&app, &binh).await, late_with_plan(valentine(), 2));

    // A plan on 25/12 prepares Christmas (24/12). It is An's surprise, so
    // Bình is not prepared (and learns nothing).
    set_day(&app, "2027-12-20");
    plan(&app, &an, "surprise", vn("2027-12-25", "19:00:00"), None).await;
    let christmas = holiday("christmas-2027-12-24", "christmas", "2027-12-24");
    set_day(&app, "2027-12-21");
    assert_eq!(home(&app, &an).await, late_with_plan(christmas.clone(), 3));
    assert_eq!(home(&app, &binh).await, late(christmas, false, 3));
}

#[sqlx::test]
async fn setting_an_occasion_budget_counts_as_prepared(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    link(&app, &an, &binh).await;

    set_day(&app, "2027-02-08");
    set_budget(&app, &an, VALENTINE, 500_000).await;
    // Prepared: no early reminder.
    assert_eq!(home(&app, &an).await, Value::Null);
    set_day(&app, "2027-02-10");
    assert_eq!(home(&app, &an).await, Value::Null);
    // Prepared by the budget alone: no plan on the day (P50's second
    // "ready" line).
    set_day(&app, "2027-02-12");
    assert_eq!(home(&app, &an).await, late(valentine(), true, 2));
    // An's budget is An's: Bình is not prepared.
    assert_eq!(home(&app, &binh).await, late(valentine(), false, 2));
}

#[sqlx::test]
async fn birthday_and_anniversary_are_reminded_like_holidays(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    link(&app, &an, &binh).await;
    birthday(&app, &an, 3, 5).await;
    expect(
        &app,
        &an,
        "PATCH",
        "/api/v1/couple",
        json!({ "anniversary_on": "2025-06-10" }),
        200,
    )
    .await;
    let birthday = calendar("birthday-2027-05-03", "birthday", "2027-05-03");
    let anniversary = calendar("anniversary-2027-06-10", "anniversary", "2027-06-10");

    set_day(&app, "2027-04-28");
    assert_eq!(home(&app, &an).await, early(birthday.clone(), 5));
    // The birthday is in An's notes only.
    assert_eq!(home(&app, &binh).await, Value::Null);
    set_day(&app, "2027-05-01");
    assert_eq!(home(&app, &an).await, late(birthday, false, 2));
    set_day(&app, "2027-05-03");
    assert_eq!(home(&app, &an).await, Value::Null);

    set_day(&app, "2027-06-05");
    assert_eq!(home(&app, &an).await, early(anniversary.clone(), 5));
    assert_eq!(home(&app, &binh).await, early(anniversary.clone(), 5));
    set_day(&app, "2027-06-09");
    assert_eq!(home(&app, &an).await, late(anniversary.clone(), false, 1));
    assert_eq!(home(&app, &binh).await, late(anniversary, false, 1));
}

#[sqlx::test]
async fn gender_rule_applies_to_reminders(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    link(&app, &an, &binh).await;
    gender(&app, &an, "male").await;
    gender(&app, &binh, "female").await;

    set_day(&app, "2027-03-04");
    assert_eq!(
        home(&app, &an).await,
        early(
            holiday("womens_day-2027-03-08", "womens_day", "2027-03-08"),
            4
        )
    );
    assert_eq!(home(&app, &binh).await, Value::Null, "no 8/3 for women");

    set_day(&app, "2027-10-16");
    assert_eq!(
        home(&app, &an).await,
        early(
            holiday("vn_womens_day-2027-10-20", "vn_womens_day", "2027-10-20"),
            4
        )
    );
    assert_eq!(home(&app, &binh).await, Value::Null, "no 20/10 for women");

    set_day(&app, "2027-11-15");
    assert_eq!(home(&app, &an).await, Value::Null, "no 19/11 for men");
    assert_eq!(
        home(&app, &binh).await,
        early(holiday("mens_day-2027-11-19", "mens_day", "2027-11-19"), 4)
    );
}

#[sqlx::test]
async fn single_user_without_notes_gets_no_holiday_reminder(pool: PgPool) {
    let app = TestApp::new(pool);
    let chi = register(&app, "chi@example.com").await;
    let dung = register(&app, "dung@example.com").await;

    set_day(&app, "2027-02-09");
    assert_eq!(home(&app, &chi).await, Value::Null);
    // A note about the partner makes Chi eligible (O11(b)).
    note(&app, &chi, "thích hoa hồng").await;
    assert_eq!(home(&app, &chi).await, early(valentine(), 5));
    // So does a birthday alone.
    birthday(&app, &dung, 1, 9).await;
    assert_eq!(home(&app, &dung).await, early(valentine(), 5));
}

#[sqlx::test]
async fn plan_gift_bubbles_appear_once_per_window_at_most_three_times(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    // Single and without notes: no holiday reminder gets in the way.
    let an = register(&app, "an@example.com").await;
    let starts_at = utc(PLAN_START);
    let surprise = plan(&app, &an, "surprise", starts_at, None).await;
    let (windows, moments) = schedule(&pool, &surprise, &an).await;

    let mut shown = 0;
    let mut last_day: Option<NaiveDate> = None;
    for (i, (window, moment)) in windows.iter().zip(moments).enumerate() {
        if moment > window.start {
            app.clock.set(moment - Duration::seconds(1));
            assert_eq!(home(&app, &an).await, Value::Null, "before moment {i}");
        }
        // At most once a Vietnam day: a moment on the day of the last
        // appearance waits for the next day.
        let show_at = if last_day == Some(vn_today(moment)) {
            app.clock.set(moment);
            assert_eq!(home(&app, &an).await, Value::Null, "same day, window {i}");
            next_vn_midnight(moment)
        } else {
            moment
        };
        if show_at >= window.end {
            continue;
        }
        app.clock.set(show_at);
        assert_eq!(home(&app, &an).await, asks_budget(&surprise), "window {i}");
        app.clock.set(show_at + Duration::seconds(1));
        assert_eq!(home(&app, &an).await, Value::Null, "again in window {i}");
        let next_day = next_vn_midnight(show_at);
        if next_day < window.end {
            app.clock.set(next_day);
            assert_eq!(home(&app, &an).await, Value::Null, "next day, window {i}");
        }
        shown += 1;
        last_day = Some(vn_today(show_at));
    }
    // Ten-day windows: at least two appearances, at most three.
    assert!((2..=3).contains(&shown), "{shown}");
    for at in [
        starts_at - Duration::seconds(1),
        starts_at,
        starts_at + Duration::days(1),
    ] {
        app.clock.set(at);
        assert_eq!(home(&app, &an).await, Value::Null, "at {at}");
    }
    let stored: (i16,) =
        sqlx::query_as("SELECT next_window FROM gift_occasions WHERE user_id = $1")
            .bind(an.id)
            .fetch_one(&pool)
            .await
            .expect("state");
    assert_eq!(stored.0, 3);
}

#[sqlx::test]
async fn first_plan_bubble_asks_budget_when_missing(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    link(&app, &an, &binh).await;
    let wish_id = wish(&app, &binh, CANARY_WISH).await;
    let together = plan(&app, &an, "together", utc(PLAN_START), None).await;
    let key = format!("plan-{together}");
    let (windows, moments) = schedule(&pool, &together, &an).await;

    app.clock.set(moments[0]);
    assert_eq!(on_plan(&app, &an, &together).await, asks_budget(&together));
    set_budget(&app, &an, &key, 500_000).await;
    // The next window, on another day: the first gift, picked as a fresh
    // round would.
    app.clock.set(windows[1].end - Duration::seconds(1));
    let res = cat(
        &app,
        &an,
        json!({ "context": "date_plan", "plan_id": together }),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(
        res.body,
        json!({ "bubble": {
            "kind": "gift",
            "occasion": plan_occasion(&together),
            "budget_required": false,
            "suggestion": {
                "gift_name": "Nến thơm",
                "price": { "min_vnd": 300_000, "max_vnd": 300_000 },
                "reason": { "kind": "very_wanted", "tag": null }
            }
        }})
    );
    let text = res.text.to_lowercase();
    for needle in ["canarygiftwish", "rất muốn", wish_id.as_str()] {
        assert!(!text.contains(needle), "`{needle}` in {}", res.text);
    }
    // The gift is the one being shown: "Chốt món này" chooses it.
    answer(&app, &an, &key, "chosen").await;
}

#[sqlx::test]
async fn gift_bubble_with_a_budget_does_not_spend_the_suggestion_limit(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    link(&app, &an, &binh).await;
    let wish_id = wish(&app, &binh, CANARY_WISH).await;
    let together = plan(&app, &an, "together", utc(PLAN_START), Some(500_000)).await;
    let key = format!("plan-{together}");
    let (_, moments) = schedule(&pool, &together, &an).await;

    app.clock.set(moments[0]);
    let res = cat(&app, &an, json!({ "context": "home" })).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let bubble = &res.body["bubble"];
    assert_eq!(bubble["kind"], "gift", "{}", res.text);
    assert_eq!(bubble["budget_required"], false);
    assert_eq!(bubble["suggestion"]["gift_name"], "Nến thơm");
    let text = res.text.to_lowercase();
    for needle in ["canarygiftwish", "rất muốn", wish_id.as_str(), "500000"] {
        assert!(!text.contains(needle), "`{needle}` in {}", res.text);
    }
    // All 30 suggestions of the 10 minutes are still there.
    for n in 0..30 {
        let res = send(
            &app,
            &an,
            "POST",
            "/api/v1/gifts/suggestion",
            json!({ "occasion": key, "restart": true }),
        )
        .await;
        assert_eq!(res.status, StatusCode::OK, "call {n}: {}", res.text);
    }
    let res = send(
        &app,
        &an,
        "POST",
        "/api/v1/gifts/suggestion",
        json!({ "occasion": key, "restart": true }),
    )
    .await;
    assert_error(&res, StatusCode::TOO_MANY_REQUESTS, "rate_limited");
}

#[sqlx::test]
async fn answering_stops_plan_bubbles(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    idea(&pool).await;
    let mut cases = Vec::new();
    for (n, reply) in ["chosen", "self", "none", ""].into_iter().enumerate() {
        let user = register(&app, &format!("user{n}@example.com")).await;
        let surprise = plan(&app, &user, "surprise", utc(PLAN_START), Some(500_000)).await;
        cases.push((user, surprise, reply));
    }
    for (user, surprise, reply) in &cases {
        let (windows, moments) = schedule(&pool, surprise, user).await;
        app.clock.set(moments[0]);
        let first = on_plan(&app, user, surprise).await;
        assert_eq!(first["suggestion"]["gift_name"], "Hộp quà nhỏ", "{first}");
        if !reply.is_empty() {
            answer(&app, user, &format!("plan-{surprise}"), reply).await;
        }
        for (i, window) in windows.iter().enumerate().skip(1) {
            app.clock.set(window.end - Duration::seconds(1));
            let next = on_plan(&app, user, surprise).await;
            if reply.is_empty() {
                // Unanswered: the cat comes back in each window.
                assert_eq!(next["kind"], "gift", "window {i}: {next}");
            } else {
                assert_eq!(next, Value::Null, "{reply}, window {i}");
            }
        }
    }
}

#[sqlx::test]
async fn together_plan_partners_have_independent_schedules(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    link(&app, &an, &binh).await;
    let together = plan(&app, &an, "together", utc(PLAN_START), None).await;
    let (windows, an_moments) = schedule(&pool, &together, &an).await;
    let (_, binh_moments) = schedule(&pool, &together, &binh).await;
    assert_ne!(an_moments[0], binh_moments[0]);

    let (first, second, first_at, second_at) = if an_moments[0] < binh_moments[0] {
        (an, binh, an_moments[0], binh_moments[0])
    } else {
        (binh, an, binh_moments[0], an_moments[0])
    };
    app.clock.set(first_at);
    assert_eq!(
        on_plan(&app, &first, &together).await,
        asks_budget(&together)
    );
    assert_eq!(on_plan(&app, &second, &together).await, Value::Null);
    app.clock.set(second_at);
    assert_eq!(
        on_plan(&app, &second, &together).await,
        asks_budget(&together)
    );
    assert_eq!(on_plan(&app, &first, &together).await, Value::Null);

    // An's answer ends An's suggestions only.
    answer(&app, &an, &format!("plan-{together}"), "none").await;
    app.clock.set(windows[1].end - Duration::seconds(1));
    assert_eq!(on_plan(&app, &an, &together).await, Value::Null);
    assert_eq!(
        on_plan(&app, &binh, &together).await,
        asks_budget(&together)
    );
}

#[sqlx::test]
async fn partners_surprise_plan_never_produces_a_bubble_for_partner(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    link(&app, &an, &binh).await;
    // Before any reminder window of Christmas (from 17/12).
    let surprise = plan(&app, &an, "surprise", vn("2026-12-10", "19:00:00"), None).await;
    let (windows, an_moments) = schedule(&pool, &surprise, &an).await;
    let (_, binh_moments) = schedule(&pool, &surprise, &binh).await;

    let mut times: Vec<DateTime<Utc>> = an_moments.into_iter().chain(binh_moments).collect();
    times.extend(windows.iter().map(|w| w.end - Duration::seconds(1)));
    times.sort();
    for at in times {
        app.clock.set(at);
        assert_eq!(home(&app, &binh).await, Value::Null, "Bình at {at}");
        let res = cat(
            &app,
            &binh,
            json!({ "context": "date_plan", "plan_id": surprise }),
        )
        .await;
        assert_error(&res, StatusCode::NOT_FOUND, "not_found");
    }
    app.clock.set(an_moments[0]);
    assert_eq!(home(&app, &an).await, asks_budget(&surprise));
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM gift_occasions WHERE user_id = $1")
        .bind(binh.id)
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(rows, 0, "nothing stored for Bình");
}

#[sqlx::test]
async fn two_tabs_at_once_never_show_the_same_occasion_twice(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let late_valentine = late(valentine(), false, 3);
    let early_birthday = early(calendar("birthday-2027-02-17", "birthday", "2027-02-17"), 6);
    // Reminders: two due occasions, four calls (two at once, then two).
    for n in 0..5 {
        app.clock.set(crate::common::default_start());
        let user = register(&app, &format!("tab{n}@example.com")).await;
        note(&app, &user, "thích hoa").await;
        birthday(&app, &user, 17, 2).await;
        set_day(&app, "2027-02-11");
        let body = json!({ "context": "home" });
        let (a, b) = tokio::join!(
            bubble(&app, &user, body.clone()),
            bubble(&app, &user, body.clone())
        );
        let c = home(&app, &user).await;
        let d = home(&app, &user).await;
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for bubble in [&a, &b, &c, &d].into_iter().filter(|b| !b.is_null()) {
            *seen.entry(bubble.to_string()).or_default() += 1;
        }
        let expected: BTreeMap<String, usize> = [
            (late_valentine.to_string(), 1),
            (early_birthday.to_string(), 1),
        ]
        .into();
        assert_eq!(seen, expected, "round {n}: {a} {b} {c} {d}");
    }

    // Plan suggestions: two tabs at the moment, on the plan page and on the
    // home page.
    app.clock.set(crate::common::default_start());
    let mut plans = Vec::new();
    for n in 0..5 {
        let user = register(&app, &format!("plan{n}@example.com")).await;
        let surprise = plan(&app, &user, "surprise", utc(PLAN_START), None).await;
        plans.push((user, surprise));
    }
    for (user, surprise) in &plans {
        let (windows, moments) = schedule(&pool, surprise, user).await;
        app.clock.set(moments[0]);
        let body = json!({ "context": "date_plan", "plan_id": surprise });
        let (a, b) = tokio::join!(
            bubble(&app, user, body.clone()),
            bubble(&app, user, body.clone())
        );
        let shown: Vec<&Value> = [&a, &b].into_iter().filter(|b| !b.is_null()).collect();
        assert_eq!(shown, [&asks_budget(surprise)], "plan page: {a} {b}");

        app.clock.set(windows[1].end - Duration::seconds(1));
        let body = json!({ "context": "home" });
        let (a, b) = tokio::join!(
            bubble(&app, user, body.clone()),
            bubble(&app, user, body.clone())
        );
        let shown: Vec<&Value> = [&a, &b].into_iter().filter(|b| !b.is_null()).collect();
        assert_eq!(shown, [&asks_budget(surprise)], "home: {a} {b}");
    }
}

#[sqlx::test]
async fn date_plan_context_only_shows_that_plan(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let first = plan(&app, &an, "surprise", utc(PLAN_START), None).await;
    let second = plan(&app, &an, "surprise", utc(PLAN_START), None).await;
    let cancelled = plan(&app, &an, "surprise", utc(PLAN_START), None).await;
    expect(
        &app,
        &an,
        "DELETE",
        &format!("/api/v1/date-plans/{cancelled}"),
        json!({}),
        204,
    )
    .await;
    let (_, first_moments) = schedule(&pool, &first, &an).await;
    let (_, second_moments) = schedule(&pool, &second, &an).await;
    // Both plans are due; a birthday reminder too.
    let at = first_moments[0].max(second_moments[0]);
    app.clock.set(at);
    let day = vn_today(at) + Duration::days(5);
    birthday(&app, &an, day.day(), day.month()).await;

    assert_eq!(on_plan(&app, &an, &first).await, asks_budget(&first));
    assert_eq!(on_plan(&app, &an, &first).await, Value::Null);
    assert_eq!(on_plan(&app, &an, &cancelled).await, Value::Null);
    assert_eq!(on_plan(&app, &an, &second).await, asks_budget(&second));
    let birthday_key = format!("birthday-{day}");
    assert_eq!(
        home(&app, &an).await,
        early(calendar(&birthday_key, "birthday", &day.to_string()), 5)
    );
    assert_eq!(home(&app, &an).await, Value::Null);

    // An unknown plan is 404 like every route; a plan that has started
    // answers no bubble.
    let res = cat(
        &app,
        &an,
        json!({ "context": "date_plan", "plan_id": Uuid::new_v4() }),
    )
    .await;
    assert_error(&res, StatusCode::NOT_FOUND, "not_found");
    app.clock.set(utc(PLAN_START) + Duration::hours(1));
    assert_eq!(on_plan(&app, &an, &first).await, Value::Null);
}

/// Every answer Bình can get from the API about himself, his couple and
/// the plans he sees.
async fn binh_view(app: &TestApp, binh: &User, together: &str) -> Value {
    let mut all = serde_json::Map::new();
    for path in [
        "/api/v1/me".to_owned(),
        "/api/v1/couple".to_owned(),
        "/api/v1/wishes".to_owned(),
        "/api/v1/partner-notes".to_owned(),
        "/api/v1/note-prompts".to_owned(),
        "/api/v1/date-plans".to_owned(),
        format!("/api/v1/date-plans/{together}"),
        "/api/v1/gifts/occasions".to_owned(),
    ] {
        let res = app.get(&path).bearer(&token(app, binh)).send().await;
        assert_eq!(res.status, StatusCode::OK, "{path}: {}", res.text);
        all.insert(path, res.body);
    }
    Value::Object(all)
}

#[sqlx::test]
async fn cat_next_never_notifies_the_plan_socket(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    link(&app, &an, &binh).await;
    wish(&app, &binh, CANARY_WISH).await;
    let together = plan(&app, &binh, "together", utc(PLAN_START), None).await;
    set_budget(&app, &an, &format!("plan-{together}"), 500_000).await;
    let (_, moments) = schedule(&pool, &together, &an).await;

    app.clock.set(moments[0]);
    let addr = spawn_server(app.state.clone()).await;
    let mut socket = open(addr, &together, &token(&app, &binh)).await;
    let before = binh_view(&app, &binh, &together).await;

    let shown = on_plan(&app, &an, &together).await;
    assert_eq!(shown["suggestion"]["gift_name"], "Nến thơm", "{shown}");
    home(&app, &an).await;
    home(&app, &an).await;

    // Review Focus 2: Bình's answers are the same, nothing of his is
    // stored, and his plan socket stayed silent.
    assert_eq!(binh_view(&app, &binh, &together).await, before);
    socket.assert_silent(StdDuration::from_millis(500)).await;
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM gift_occasions WHERE user_id = $1")
        .bind(binh.id)
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(rows, 0);
}

#[sqlx::test]
async fn bad_bodies_are_refused_before_counting_and_the_61st_call_is_429(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;

    for (body, field, code) in [
        (json!({ "context": "office" }), "context", "invalid_choice"),
        (json!({ "context": "date_plan" }), "plan_id", "required"),
        (
            json!({ "context": "date_plan", "plan_id": null }),
            "plan_id",
            "required",
        ),
        (
            json!({ "context": "date_plan", "plan_id": "abc" }),
            "plan_id",
            "invalid",
        ),
        (
            json!({ "context": "home", "plan_id": Uuid::new_v4() }),
            "plan_id",
            "not_allowed",
        ),
    ] {
        let res = cat(&app, &an, body.clone()).await;
        assert_error(&res, StatusCode::UNPROCESSABLE_ENTITY, "validation_error");
        assert_eq!(res.body["error"]["fields"][field], json!([code]), "{body}");
    }
    for body in [
        json!({}),
        json!({ "context": "home", "extra": 1 }),
        json!({ "context": 1 }),
    ] {
        let res = cat(&app, &an, body.clone()).await;
        assert_error(&res, StatusCode::BAD_REQUEST, "invalid_json");
    }

    // 60 calls in 10 minutes; the refused bodies above did not count.
    for n in 0..60 {
        let res = cat(&app, &an, json!({ "context": "home" })).await;
        assert_eq!(res.status, StatusCode::OK, "call {n}: {}", res.text);
    }
    let res = cat(&app, &an, json!({ "context": "home" })).await;
    assert_error(&res, StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    assert!(
        res.headers.get(header::RETRY_AFTER).is_some(),
        "{:?}",
        res.headers
    );
    // Per person.
    let res = cat(&app, &binh, json!({ "context": "home" })).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    app.clock
        .advance(Duration::minutes(10) + Duration::seconds(1));
    let res = cat(&app, &an, json!({ "context": "home" })).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
}

#[sqlx::test]
async fn route_requires_a_token_and_is_no_store(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = register(&app, "an@example.com").await;
    let res = app
        .post(CAT)
        .json(&json!({ "context": "home" }))
        .send()
        .await;
    assert_error(&res, StatusCode::UNAUTHORIZED, "unauthorized");
    let no_store = |res: &TestResponse| {
        res.headers
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
    };
    assert_eq!(no_store(&res).as_deref(), Some("no-store"));
    let res = cat(&app, &an, json!({ "context": "home" })).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body, json!({ "bubble": null }));
    assert_eq!(no_store(&res).as_deref(), Some("no-store"));
}

#[sqlx::test]
async fn reminders_follow_vietnam_day_boundaries(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    link(&app, &an, &binh).await;
    let chi = register(&app, "chi@example.com").await;
    note(&app, &chi, "thích hoa").await;
    let dung = register(&app, "dung@example.com").await;
    note(&app, &dung, "thích hoa").await;

    // T-8 until the last second of 6/2 in Vietnam, T-7 from midnight
    // (17:00 UTC the day before).
    app.clock.set(vn("2027-02-06", "23:59:59"));
    assert_eq!(home(&app, &an).await, Value::Null);
    app.clock.set(utc("2027-02-06T17:00:00Z"));
    assert_eq!(app.clock.now(), vn("2027-02-07", "00:00:00"));
    assert_eq!(home(&app, &an).await, early(valentine(), 7));

    // T-1 until the last second of 13/2; nothing from midnight of 14/2.
    app.clock.set(vn("2027-02-13", "23:59:59"));
    assert_eq!(home(&app, &chi).await, late(valentine(), false, 1));
    app.clock.set(vn("2027-02-14", "00:00:00"));
    assert_eq!(home(&app, &dung).await, Value::Null);
}

#[sqlx::test]
async fn a_gift_chosen_for_the_holiday_stops_the_plan_on_its_day(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    idea(&pool).await;
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    link(&app, &an, &binh).await;
    // An chooses a Valentine gift while no plan is on that day yet.
    set_budget(&app, &an, VALENTINE, 500_000).await;
    expect(
        &app,
        &an,
        "POST",
        "/api/v1/gifts/suggestion",
        json!({ "occasion": VALENTINE, "restart": true }),
        200,
    )
    .await;
    answer(&app, &an, VALENTINE, "chosen").await;
    // Then a plan on 14/2: one evening, one occasion (P49), already answered.
    let together = plan(&app, &an, "together", vn("2027-02-14", "19:00:00"), None).await;
    let (windows, moments) = schedule(&pool, &together, &an).await;
    let mut times: Vec<DateTime<Utc>> = moments.to_vec();
    times.extend(windows.iter().map(|w| w.end - Duration::seconds(1)));
    times.sort();
    for at in times {
        app.clock.set(at);
        let res = home(&app, &an).await;
        assert!(
            res.is_null() || res["kind"] == "reminder",
            "home at {at}: {res}"
        );
        assert_eq!(
            on_plan(&app, &an, &together).await,
            Value::Null,
            "plan at {at}"
        );
    }
    let plan_rows: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM gift_occasions WHERE user_id = $1 AND occasion_key LIKE 'plan-%'",
    )
    .bind(an.id)
    .fetch_one(&pool)
    .await
    .expect("count");
    assert_eq!(plan_rows, 0, "no appearance recorded for the plan");
    // Bình answered nothing: his own schedule still runs.
    let (_, binh_moments) = schedule(&pool, &together, &binh).await;
    app.clock.set(binh_moments[0]);
    assert_eq!(
        on_plan(&app, &binh, &together).await,
        asks_budget(&together)
    );
}

#[sqlx::test]
async fn a_changed_start_time_recomputes_windows_without_reopening_used_ones(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let surprise = plan(&app, &an, "surprise", utc(PLAN_START), None).await;
    let (_, moments) = schedule(&pool, &surprise, &an).await;
    let first_shown = moments[0];
    app.clock.set(first_shown);
    assert_eq!(on_plan(&app, &an, &surprise).await, asks_budget(&surprise));

    // Thirty days later: windows of twenty days each. Now is still in the
    // new first window, which was already used.
    let new_start = utc(PLAN_START) + Duration::days(30);
    expect(
        &app,
        &an,
        "PATCH",
        &format!("/api/v1/date-plans/{surprise}"),
        json!({ "starts_at": new_start }),
        200,
    )
    .await;
    let (windows, moments) = schedule(&pool, &surprise, &an).await;
    assert_eq!(windows[2].end, new_start);
    for at in [
        moments[0].max(app.clock.now()),
        windows[0].end - Duration::seconds(1),
    ] {
        app.clock.set(at);
        assert_eq!(
            on_plan(&app, &an, &surprise).await,
            Value::Null,
            "window 0 at {at}"
        );
    }
    let mut last = first_shown;
    for i in 1..3 {
        last = shows_at(moments[i], last);
        app.clock.set(last);
        assert_eq!(
            on_plan(&app, &an, &surprise).await,
            asks_budget(&surprise),
            "window {i}"
        );
        app.clock.set(windows[i].end - Duration::seconds(1));
        assert_eq!(
            on_plan(&app, &an, &surprise).await,
            Value::Null,
            "again in {i}"
        );
    }
}

#[sqlx::test]
async fn a_missed_window_is_skipped(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let surprise = plan(&app, &an, "surprise", utc(PLAN_START), None).await;
    let (windows, moments) = schedule(&pool, &surprise, &an).await;

    // First open in window 1: window 0 is gone for good.
    app.clock.set(moments[1]);
    assert_eq!(home(&app, &an).await, asks_budget(&surprise));
    for at in [
        moments[1] + Duration::seconds(1),
        next_vn_midnight(moments[1]),
        windows[1].end - Duration::seconds(1),
    ] {
        if at < windows[1].end {
            app.clock.set(at);
            assert_eq!(home(&app, &an).await, Value::Null, "window 1 at {at}");
        }
    }
    app.clock.set(shows_at(moments[2], moments[1]));
    assert_eq!(home(&app, &an).await, asks_budget(&surprise));
    app.clock.set(windows[2].end - Duration::seconds(1));
    assert_eq!(home(&app, &an).await, Value::Null);
    let stored: (i16,) =
        sqlx::query_as("SELECT next_window FROM gift_occasions WHERE user_id = $1")
            .bind(an.id)
            .fetch_one(&pool)
            .await
            .expect("state");
    assert_eq!(stored.0, 3);
}
