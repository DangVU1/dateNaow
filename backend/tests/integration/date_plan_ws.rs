//! The date plan WebSocket (plan 3 Task 9, P42, DECISIONS #35): origin
//! check before the upgrade, authentication by the first message, one
//! `4404` for every plan the user may not watch, data-free `ready`,
//! `changed` and `cancelled` signals, and nothing at all for the private
//! writes (gift budget, location, suggestions).
//!
//! Each test serves the real router on a local port (`spawn_server`) with
//! the same `AppState` as its `TestApp`, so REST calls and sockets share
//! one hub. The clock of the use cases is the `TestApp`'s fake clock
//! (2026-11-25T09:00:00Z; plans start three days later); the socket's own
//! timers run on real time. Messages are awaited with bounded waits, never
//! slept for, except where the test is about time itself.

use std::time::Duration as StdDuration;

use axum::http::StatusCode;
use chrono::Duration;
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio_tungstenite::tungstenite::{Bytes, Message};
use uuid::Uuid;

use datenaow::modules::users::domain::{Email, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use datenaow::shared::actor::Role;

use crate::common::ws::{
    Ended, SILENCE, TEST_ORIGIN, WAIT, WsClient, connect, open, plan_socket_path, spawn_server,
};
use crate::common::{TestApp, TestResponse, default_start, test_config};

const PASSWORD: &str = "correct horse battery";

const CLOSE_POLICY: u16 = 1008;
const CLOSE_BAD_TOKEN: u16 = 4401;
const CLOSE_NOT_FOUND: u16 = 4404;
const CLOSE_AUTH_TIMEOUT: u16 = 4408;
const CLOSE_CANCELLED: u16 = 4410;

struct User {
    token: String,
}

async fn user(app: &TestApp, email: &str) -> User {
    let res = app.register(email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    let token = res.body["access_token"]
        .as_str()
        .expect("access_token is a string")
        .to_owned();
    User { token }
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

/// An and Bình linked through the API, Chi alone, a together plan of An's,
/// and the app served on a local port.
struct Fixture {
    app: TestApp,
    addr: std::net::SocketAddr,
    an: User,
    binh: User,
    chi: User,
    plan: String,
}

async fn fixture(pool: PgPool) -> Fixture {
    fixture_with(TestApp::new(pool)).await
}

async fn fixture_with(app: TestApp) -> Fixture {
    let an = user(&app, "an@example.com").await;
    let binh = user(&app, "binh@example.com").await;
    let chi = user(&app, "chi@example.com").await;
    app.link(&an.token, &binh.token).await;
    let plan = create_plan(&app, &an.token, "together").await;
    let addr = spawn_server(app.state.clone()).await;
    Fixture {
        app,
        addr,
        an,
        binh,
        chi,
        plan,
    }
}

/// A plan of `mode` by `token`'s user, starting in three days; its id.
async fn create_plan(app: &TestApp, token: &str, mode: &str) -> String {
    let res = app
        .post("/api/v1/date-plans")
        .bearer(token)
        .json(&json!({
            "mode": mode,
            "starts_at": (default_start() + Duration::days(3)).to_rfc3339(),
            "outing_budget_vnd": 500000
        }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["id"].as_str().expect("id").to_owned()
}

/// Adds a custom place line; its id.
async fn add_item(app: &TestApp, token: &str, plan: &str, name: &str) -> String {
    let res = app
        .post(&format!("/api/v1/date-plans/{plan}/items"))
        .bearer(token)
        .json(&json!({ "custom_name": name, "custom_address": "1 Pasteur" }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["id"].as_str().expect("id").to_owned()
}

async fn cancel(app: &TestApp, token: &str, plan: &str) {
    let res = app
        .delete(&format!("/api/v1/date-plans/{plan}"))
        .bearer(token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
}

fn assert_success(what: &str, res: &TestResponse) {
    assert!(
        res.status.is_success(),
        "{what}: {} {}",
        res.status,
        res.text
    );
}

/// Opens a socket to `plan` with `token` and returns the close code the
/// server ends it with, failing if it sends anything first.
async fn refused_with(f: &Fixture, plan: &str, token: &str) -> Option<u16> {
    let mut ws = connect(f.addr, &plan_socket_path(plan), Some(TEST_ORIGIN))
        .await
        .expect("upgrade accepted");
    ws.auth(token).await;
    ws.close_code().await
}

async fn expect_type(ws: &mut WsClient, kind: &str) -> Value {
    let message = ws.next_json(WAIT).await;
    assert_eq!(message, json!({ "type": kind }));
    message
}

/// Waits up to `WAIT` until the hub watches `n` plans (sockets leave it
/// asynchronously, when the server notices the disconnect).
async fn wait_for_watched(app: &TestApp, n: usize) {
    let deadline = tokio::time::Instant::now() + WAIT;
    while app.state.date_plan_hub.watched_plan_count() != n {
        assert!(
            tokio::time::Instant::now() < deadline,
            "hub still watches {} plans, expected {n}",
            app.state.date_plan_hub.watched_plan_count()
        );
        tokio::time::sleep(StdDuration::from_millis(10)).await;
    }
}

#[sqlx::test]
async fn member_gets_ready_then_changed_when_partner_adds_item(pool: PgPool) {
    let f = fixture(pool).await;
    let mut an = open(f.addr, &f.plan, &f.an.token).await;

    add_item(&f.app, &f.binh.token, &f.plan, "Quán Bình").await;

    expect_type(&mut an, "changed").await;
    an.assert_silent(SILENCE).await;
}

#[sqlx::test]
async fn both_sockets_get_changed_after_pick_and_accept(pool: PgPool) {
    let f = fixture(pool).await;
    let mut an = open(f.addr, &f.plan, &f.an.token).await;
    let mut binh = open(f.addr, &f.plan, &f.binh.token).await;

    let item = add_item(&f.app, &f.an.token, &f.plan, "Quán An").await;
    for ws in [&mut an, &mut binh] {
        expect_type(ws, "changed").await;
    }

    let pick = f
        .app
        .post(&format!("/api/v1/date-plans/{}/picks", f.plan))
        .bearer(&f.an.token)
        .json(&json!({ "item_id": item }))
        .send()
        .await;
    assert_eq!(pick.status, StatusCode::CREATED, "{}", pick.text);
    let pick_id = pick.body["id"].as_str().expect("pick id");
    for ws in [&mut an, &mut binh] {
        expect_type(ws, "changed").await;
    }

    let accept = f
        .app
        .post(&format!(
            "/api/v1/date-plans/{}/picks/{pick_id}/respond",
            f.plan
        ))
        .bearer(&f.binh.token)
        .json(&json!({ "accept": true }))
        .send()
        .await;
    assert_success("accept", &accept);
    for ws in [&mut an, &mut binh] {
        expect_type(ws, "changed").await;
        ws.assert_silent(SILENCE).await;
    }
}

#[sqlx::test]
async fn withdraw_and_plan_edits_send_changed(pool: PgPool) {
    let f = fixture(pool).await;
    let mut binh = open(f.addr, &f.plan, &f.binh.token).await;

    let item = add_item(&f.app, &f.an.token, &f.plan, "Quán An").await;
    expect_type(&mut binh, "changed").await;
    let pick = f
        .app
        .post(&format!("/api/v1/date-plans/{}/picks", f.plan))
        .bearer(&f.an.token)
        .json(&json!({ "item_id": item }))
        .send()
        .await;
    assert_eq!(pick.status, StatusCode::CREATED, "{}", pick.text);
    expect_type(&mut binh, "changed").await;
    let pick_id = pick.body["id"].as_str().expect("pick id");

    let withdrawn = f
        .app
        .delete(&format!("/api/v1/date-plans/{}/picks/{pick_id}", f.plan))
        .bearer(&f.an.token)
        .send()
        .await;
    assert_success("withdraw", &withdrawn);
    expect_type(&mut binh, "changed").await;

    // The outing budget, then the time.
    for body in [
        json!({ "outing_budget_vnd": 700000 }),
        json!({ "starts_at": (default_start() + Duration::days(4)).to_rfc3339() }),
    ] {
        let res = f
            .app
            .patch(&format!("/api/v1/date-plans/{}", f.plan))
            .bearer(&f.an.token)
            .json(&body)
            .send()
            .await;
        assert_success("update", &res);
        expect_type(&mut binh, "changed").await;
    }
    binh.assert_silent(SILENCE).await;
}

#[sqlx::test]
async fn no_auth_message_closes_with_4408(pool: PgPool) {
    let mut config = test_config();
    config.ws_auth_timeout = StdDuration::from_millis(200);
    let f = fixture_with(TestApp::with_config(pool, config)).await;

    let mut ws = connect(f.addr, &plan_socket_path(&f.plan), Some(TEST_ORIGIN))
        .await
        .expect("upgrade accepted");
    // Nothing is sent before the auth message, only the close.
    assert_eq!(ws.close_code().await, Some(CLOSE_AUTH_TIMEOUT));
    wait_for_watched(&f.app, 0).await;
}

#[sqlx::test]
async fn client_that_answers_no_pings_is_dropped(pool: PgPool) {
    let mut config = test_config();
    config.ws_ping_period = StdDuration::from_millis(200);
    let f = fixture_with(TestApp::with_config(pool, config)).await;
    let mut an = open(f.addr, &f.plan, &f.an.token).await;
    let mut binh = open(f.addr, &f.plan, &f.binh.token).await;

    // Bình keeps reading, so the client answers every ping with a pong and
    // the socket stays open over many periods. Meanwhile An's client reads
    // nothing, so it answers no ping. Real time on purpose: the test is
    // about the ping timer.
    binh.assert_silent(StdDuration::from_millis(1200)).await;

    // After two unanswered pings the server dropped An's connection,
    // without a close frame.
    assert_eq!(an.ended(WAIT).await, Ended::Dropped);

    // Bình's socket is still open (it keeps answering pings while it reads)
    // and An's left the hub. No REST call here: Bình reads nothing while one
    // runs, so a slow request under a busy test run could drop Bình too.
    binh.assert_silent(SILENCE).await;
    wait_for_watched(&f.app, 1).await;
    binh.close_normally().await;
    wait_for_watched(&f.app, 0).await;
}

#[sqlx::test]
async fn socket_closes_with_4401_when_its_token_expires(pool: PgPool) {
    let f = fixture(pool).await;
    // The token was issued at the fake clock's start and lives 15 minutes:
    // 2 seconds are left when the socket authenticates.
    f.app
        .clock
        .advance(Duration::minutes(15) - Duration::seconds(2));
    let mut an = open(f.addr, &f.plan, &f.an.token).await;

    // Open until the token expires (real time from here on), then closed.
    an.assert_silent(SILENCE).await;
    assert_eq!(an.close_code().await, Some(CLOSE_BAD_TOKEN));
    wait_for_watched(&f.app, 0).await;

    // A fresh token opens a new socket.
    let token = sign_in(&f.app, "an@example.com").await;
    let mut an = open(f.addr, &f.plan, &token).await;
    an.assert_silent(SILENCE).await;
}

#[sqlx::test]
async fn socket_outlives_request_timeout(pool: PgPool) {
    // Only the socket's server gets the 1 s request timeout; the REST
    // set-up keeps the usual one, so a slow pool under a busy test run
    // cannot turn it into a 408.
    let f = fixture(pool).await;
    let mut state = f.app.state.clone();
    let mut config = (*state.config).clone();
    config.request_timeout = StdDuration::from_secs(1);
    state.config = std::sync::Arc::new(config);
    // Same hub (shared `Arc`), so REST writes still reach this socket.
    let addr = spawn_server(state).await;
    let mut an = open(addr, &f.plan, &f.an.token).await;

    // Real time on purpose: the request timeout must not cut the
    // upgraded connection.
    tokio::time::sleep(StdDuration::from_secs(2)).await;
    add_item(&f.app, &f.binh.token, &f.plan, "Quán Bình").await;

    expect_type(&mut an, "changed").await;
}

#[sqlx::test]
async fn missing_origin_is_rejected(pool: PgPool) {
    let f = fixture(pool).await;
    let refused = connect(f.addr, &plan_socket_path(&f.plan), None).await;
    assert_eq!(refused.err(), Some(StatusCode::FORBIDDEN));
    assert_eq!(f.app.state.date_plan_hub.watched_plan_count(), 0);
}

#[sqlx::test]
async fn wrong_origin_is_rejected_before_upgrade(pool: PgPool) {
    let f = fixture(pool).await;
    for origin in [
        "http://evil.example",
        "http://localhost:5174",
        "https://localhost:5173",
        "http://localhost:5173.evil.example",
        "null",
    ] {
        let refused = connect(f.addr, &plan_socket_path(&f.plan), Some(origin)).await;
        assert_eq!(refused.err(), Some(StatusCode::FORBIDDEN), "{origin}");
    }
    assert_eq!(f.app.state.date_plan_hub.watched_plan_count(), 0);
}

#[sqlx::test]
async fn plain_get_without_upgrade_is_a_bad_request(pool: PgPool) {
    let f = fixture(pool).await;
    let res = f
        .app
        .get(&plan_socket_path(&f.plan))
        .header("origin", TEST_ORIGIN)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.text);
    assert_eq!(
        res.body["error"]["code"], "websocket_required",
        "{}",
        res.text
    );

    let res = f.app.get(&plan_socket_path(&f.plan)).send().await;
    assert_eq!(res.status, StatusCode::FORBIDDEN, "{}", res.text);
}

#[sqlx::test]
async fn oversized_client_message_closes_the_socket(pool: PgPool) {
    let f = fixture(pool).await;

    // After the auth.
    let mut ws = open(f.addr, &f.plan, &f.an.token).await;
    ws.send_text(&format!(r#"{{"type":"x","pad":"{}"}}"#, "a".repeat(5000)))
        .await;
    let ended = ws.ended(WAIT).await;
    assert!(
        matches!(ended, Ended::Code(CLOSE_POLICY) | Ended::Dropped),
        "{ended:?}"
    );

    // As the first message.
    let mut ws = connect(f.addr, &plan_socket_path(&f.plan), Some(TEST_ORIGIN))
        .await
        .expect("upgrade accepted");
    ws.auth(&"a".repeat(5000)).await;
    // Never read as a token (that would close with 4401).
    let ended = ws.ended(WAIT).await;
    assert!(
        matches!(ended, Ended::Code(CLOSE_POLICY) | Ended::Dropped),
        "{ended:?}"
    );
    wait_for_watched(&f.app, 0).await;
}

#[sqlx::test]
async fn user_cancel_sends_cancelled_to_partner_socket(pool: PgPool) {
    let f = fixture(pool).await;
    let mut binh = open(f.addr, &f.plan, &f.binh.token).await;

    cancel(&f.app, &f.an.token, &f.plan).await;

    expect_type(&mut binh, "cancelled").await;
    assert_eq!(binh.close_code().await, Some(CLOSE_CANCELLED));
    wait_for_watched(&f.app, 0).await;
}

#[sqlx::test]
async fn gift_budget_change_sends_nothing_to_partner_socket(pool: PgPool) {
    let f = fixture(pool).await;
    let mut an = open(f.addr, &f.plan, &f.an.token).await;
    let mut binh = open(f.addr, &f.plan, &f.binh.token).await;

    let res = f
        .app
        .put(&format!("/api/v1/date-plans/{}/my-gift-budget", f.plan))
        .bearer(&f.an.token)
        .json(&json!({ "amount_vnd": 300000 }))
        .send()
        .await;
    assert_success("gift budget", &res);
    binh.assert_silent(SILENCE).await;
    an.assert_silent(StdDuration::ZERO).await;

    // The sockets still work: the next visible change is the first
    // message either of them gets.
    add_item(&f.app, &f.an.token, &f.plan, "Quán An").await;
    for ws in [&mut an, &mut binh] {
        expect_type(ws, "changed").await;
    }
}

#[sqlx::test]
async fn location_and_suggestions_send_nothing(pool: PgPool) {
    let f = fixture(pool).await;
    let mut an = open(f.addr, &f.plan, &f.an.token).await;
    let mut binh = open(f.addr, &f.plan, &f.binh.token).await;

    let location = f
        .app
        .put(&format!("/api/v1/date-plans/{}/my-location", f.plan))
        .bearer(&f.binh.token)
        .json(&json!({ "lat": 10.77, "lng": 106.70 }))
        .send()
        .await;
    assert_success("location", &location);
    let suggestions = f
        .app
        .get(&format!("/api/v1/date-plans/{}/suggestions", f.plan))
        .bearer(&f.binh.token)
        .send()
        .await;
    assert_success("suggestions", &suggestions);
    an.assert_silent(SILENCE).await;
    binh.assert_silent(StdDuration::ZERO).await;

    add_item(&f.app, &f.binh.token, &f.plan, "Quán Bình").await;
    for ws in [&mut an, &mut binh] {
        expect_type(ws, "changed").await;
    }
}

#[sqlx::test]
async fn bad_token_closes_with_4401(pool: PgPool) {
    let f = fixture(pool).await;
    assert_eq!(
        refused_with(&f, &f.plan, "not-a-jwt").await,
        Some(CLOSE_BAD_TOKEN)
    );

    // No token at all.
    let mut ws = connect(f.addr, &plan_socket_path(&f.plan), Some(TEST_ORIGIN))
        .await
        .expect("upgrade accepted");
    ws.send_text(r#"{"type":"auth"}"#).await;
    assert_eq!(ws.close_code().await, Some(CLOSE_BAD_TOKEN));

    // A token past its 15 minutes.
    f.app.clock.advance(Duration::minutes(16));
    assert_eq!(
        refused_with(&f, &f.plan, &f.an.token).await,
        Some(CLOSE_BAD_TOKEN)
    );
    wait_for_watched(&f.app, 0).await;
}

#[sqlx::test]
async fn partner_on_surprise_plan_and_stranger_get_4404(pool: PgPool) {
    let f = fixture(pool).await;
    let surprise = create_plan(&f.app, &f.an.token, "surprise").await;

    // Bình may not know An's surprise plan exists; Chi sees none of these.
    assert_eq!(
        refused_with(&f, &surprise, &f.binh.token).await,
        Some(CLOSE_NOT_FOUND)
    );
    for plan in [&surprise, &f.plan] {
        assert_eq!(
            refused_with(&f, plan, &f.chi.token).await,
            Some(CLOSE_NOT_FOUND)
        );
    }
    // The same code as for a plan that does not exist.
    for plan in [Uuid::new_v4().to_string(), "not-a-uuid".to_owned()] {
        assert_eq!(
            refused_with(&f, &plan, &f.an.token).await,
            Some(CLOSE_NOT_FOUND)
        );
    }
    wait_for_watched(&f.app, 0).await;

    // An watches her own surprise plan.
    let mut an = open(f.addr, &surprise, &f.an.token).await;
    an.assert_silent(StdDuration::ZERO).await;
}

#[sqlx::test]
async fn admin_gets_4404_for_plans_of_others(pool: PgPool) {
    let f = fixture(pool.clone()).await;
    let surprise = create_plan(&f.app, &f.an.token, "surprise").await;
    let changed = PgUserRepository::new(pool)
        .set_role(
            &Email::parse("chi@example.com").expect("valid email"),
            Role::Admin,
        )
        .await
        .expect("set_role runs");
    assert!(changed);
    // A fresh token, so the admin role is certainly in it.
    let admin = sign_in(&f.app, "chi@example.com").await;

    // The admin role gives no access to anyone's plans.
    for plan in [&f.plan, &surprise] {
        assert_eq!(refused_with(&f, plan, &admin).await, Some(CLOSE_NOT_FOUND));
    }
    wait_for_watched(&f.app, 0).await;
}

#[sqlx::test]
async fn confirming_a_surprise_place_sends_changed_to_its_creator(pool: PgPool) {
    let f = fixture(pool).await;
    let surprise = create_plan(&f.app, &f.an.token, "surprise").await;
    let mut an = open(f.addr, &surprise, &f.an.token).await;

    let res = f
        .app
        .post(&format!("/api/v1/date-plans/{surprise}/confirm"))
        .bearer(&f.an.token)
        .json(&json!({ "custom_name": "Nhà hàng", "custom_address": "1 Pasteur" }))
        .send()
        .await;
    assert!(res.status.is_success(), "{} {}", res.status, res.text);

    expect_type(&mut an, "changed").await;
}

#[sqlx::test]
async fn past_or_cancelled_plan_gets_4404(pool: PgPool) {
    let f = fixture(pool).await;
    let cancelled = create_plan(&f.app, &f.an.token, "together").await;
    cancel(&f.app, &f.an.token, &cancelled).await;
    for token in [&f.an.token, &f.binh.token] {
        assert_eq!(
            refused_with(&f, &cancelled, token).await,
            Some(CLOSE_NOT_FOUND)
        );
    }

    // The together plan starts in three days: one hour after its start it
    // is history. The clock move expires the tokens too.
    f.app.clock.advance(Duration::days(3) + Duration::hours(1));
    for email in ["an@example.com", "binh@example.com"] {
        let token = sign_in(&f.app, email).await;
        assert_eq!(
            refused_with(&f, &f.plan, &token).await,
            Some(CLOSE_NOT_FOUND)
        );
    }
}

#[sqlx::test]
async fn unlink_sends_cancelled_and_closes_4410_for_both(pool: PgPool) {
    let f = fixture(pool).await;
    // A surprise plan made while linked is cancelled by the unlink too (P41).
    let surprise = create_plan(&f.app, &f.an.token, "surprise").await;
    let mut an = open(f.addr, &f.plan, &f.an.token).await;
    let mut binh = open(f.addr, &f.plan, &f.binh.token).await;
    let mut an_surprise = open(f.addr, &surprise, &f.an.token).await;

    let res = f
        .app
        .delete("/api/v1/couple")
        .bearer(&f.binh.token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);

    for ws in [&mut an, &mut binh, &mut an_surprise] {
        expect_type(ws, "cancelled").await;
        assert_eq!(ws.close_code().await, Some(CLOSE_CANCELLED));
    }
    wait_for_watched(&f.app, 0).await;
}

#[sqlx::test]
async fn client_message_other_than_auth_closes_1008(pool: PgPool) {
    let f = fixture(pool).await;
    let path = plan_socket_path(&f.plan);

    // As the first message: another type, not JSON, binary.
    for first in [
        Message::text(r#"{"type":"hello","token":"x"}"#),
        Message::text("auth"),
        Message::Binary(Bytes::from_static(b"{\"type\":\"auth\"}")),
    ] {
        let mut ws = connect(f.addr, &path, Some(TEST_ORIGIN))
            .await
            .expect("upgrade accepted");
        ws.send(first).await;
        assert_eq!(ws.close_code().await, Some(CLOSE_POLICY));
    }

    // After `ready`: a second auth, or any other text.
    let token = f.an.token.clone();
    for later in [
        json!({ "type": "auth", "token": token }).to_string(),
        r#"{"type":"changed"}"#.to_owned(),
    ] {
        let mut ws = open(f.addr, &f.plan, &f.an.token).await;
        ws.send_text(&later).await;
        assert_eq!(ws.close_code().await, Some(CLOSE_POLICY));
    }

    // Control frames are fine.
    let mut ws = open(f.addr, &f.plan, &f.an.token).await;
    ws.send(Message::Ping(Bytes::from_static(b"hi"))).await;
    ws.assert_silent(SILENCE).await;
    add_item(&f.app, &f.binh.token, &f.plan, "Quán Bình").await;
    expect_type(&mut ws, "changed").await;
}

#[sqlx::test]
async fn events_carry_no_plan_data(pool: PgPool) {
    let f = fixture(pool).await;
    let mut binh = connect(f.addr, &plan_socket_path(&f.plan), Some(TEST_ORIGIN))
        .await
        .expect("upgrade accepted");
    binh.auth(&f.binh.token).await;

    let mut received = vec![binh.next_json(WAIT).await];
    add_item(&f.app, &f.an.token, &f.plan, "Quán An").await;
    received.push(binh.next_json(WAIT).await);
    cancel(&f.app, &f.an.token, &f.plan).await;
    received.push(binh.next_json(WAIT).await);
    assert_eq!(binh.close_code().await, Some(CLOSE_CANCELLED));

    let kinds: Vec<&str> = received
        .iter()
        .map(|message| {
            let object = message.as_object().expect("a JSON object");
            assert_eq!(
                object.keys().collect::<Vec<_>>(),
                ["type"],
                "only `type`: {message}"
            );
            object["type"].as_str().expect("type is a string")
        })
        .collect();
    assert_eq!(kinds, ["ready", "changed", "cancelled"]);
}

#[sqlx::test]
async fn closed_sockets_leave_no_channel(pool: PgPool) {
    let f = fixture(pool).await;
    let an = open(f.addr, &f.plan, &f.an.token).await;
    let binh = open(f.addr, &f.plan, &f.binh.token).await;
    assert_eq!(f.app.state.date_plan_hub.watched_plan_count(), 1);

    drop(an);
    // Bình still listens: a change reaches him.
    let mut binh = binh;
    add_item(&f.app, &f.an.token, &f.plan, "Quán An").await;
    expect_type(&mut binh, "changed").await;
    assert_eq!(f.app.state.date_plan_hub.watched_plan_count(), 1);

    // A normal close from the client is answered with the same code.
    binh.close_normally().await;
    assert_eq!(binh.ended(WAIT).await, Ended::Code(1000));
    wait_for_watched(&f.app, 0).await;
}
