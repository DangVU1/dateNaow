//! The place-picking chat of a date plan (plan 3 Task 7, P35, P36):
//! place cards, quick replies and custom places on together plans, one
//! pending pick per plan, answering and withdrawing it, and confirming a
//! place on a surprise plan.
//!
//! Chat lines are ordered by `seq`, never by time (DECISIONS #41: merged
//! system lines keep their place), so no test expects times to rise down
//! the chat. The `TestApp` clock starts at 2026-11-25T09:00:00Z; plans here
//! start three days later.

use std::collections::BTreeSet;

use axum::http::{StatusCode, header};
use chrono::Duration;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{CapturedLogs, TestApp, TestResponse, default_start};

const PASSWORD: &str = "correct horse battery";

/// The keys of a chat line, and nothing else (no user ids, P43).
const ITEM_KEYS: [&str; 9] = [
    "author",
    "created_at",
    "custom",
    "id",
    "kind",
    "place",
    "quick_code",
    "seq",
    "system_code",
];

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

/// An and Bình linked through the API; Chi alone, and an admin.
struct Couple {
    app: TestApp,
    pool: PgPool,
    an: User,
    binh: User,
    chi: User,
}

async fn couple(pool: PgPool) -> Couple {
    let app = TestApp::new(pool.clone());
    let an = user(&app, "an@example.com").await;
    let binh = user(&app, "binh@example.com").await;
    let chi = user(&app, "chi@example.com").await;
    sqlx::query("UPDATE users SET role = 'admin' WHERE id = $1")
        .bind(chi.id)
        .execute(&pool)
        .await
        .expect("make Chi an admin");
    app.link(&an.token, &binh.token).await;
    Couple {
        app,
        pool,
        an,
        binh,
        chi,
    }
}

/// A plan of `mode` by `token`'s user, starting in three days; its id.
async fn plan(app: &TestApp, token: &str, mode: &str) -> String {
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

/// A catalogue place, hidden or not; its id.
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

async fn hide(pool: &PgPool, place: Uuid) {
    sqlx::query("UPDATE places SET hidden_at = now() WHERE id = $1")
        .bind(place)
        .execute(pool)
        .await
        .expect("hide place");
}

fn custom(name: &str, address: &str) -> Value {
    json!({ "custom_name": name, "custom_address": address })
}

fn quick(code: &str) -> Value {
    json!({ "quick_code": code })
}

async fn add_item(app: &TestApp, token: &str, plan: &str, body: &Value) -> TestResponse {
    app.post(&format!("/api/v1/date-plans/{plan}/items"))
        .bearer(token)
        .json(body)
        .send()
        .await
}

/// Adds a line; panics unless 201. Its id.
async fn item_id(app: &TestApp, token: &str, plan: &str, body: &Value) -> String {
    let res = add_item(app, token, plan, body).await;
    assert_eq!(res.status, StatusCode::CREATED, "{body}: {}", res.text);
    res.body["id"].as_str().expect("id").to_owned()
}

async fn propose(app: &TestApp, token: &str, plan: &str, item: &str) -> TestResponse {
    app.post(&format!("/api/v1/date-plans/{plan}/picks"))
        .bearer(token)
        .json(&json!({ "item_id": item }))
        .send()
        .await
}

/// Proposes a card; panics unless 201. The pick id.
async fn pick_id(app: &TestApp, token: &str, plan: &str, item: &str) -> String {
    let res = propose(app, token, plan, item).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["id"].as_str().expect("id").to_owned()
}

async fn respond(app: &TestApp, token: &str, plan: &str, pick: &str, accept: bool) -> TestResponse {
    app.post(&format!("/api/v1/date-plans/{plan}/picks/{pick}/respond"))
        .bearer(token)
        .json(&json!({ "accept": accept }))
        .send()
        .await
}

async fn withdraw(app: &TestApp, token: &str, plan: &str, pick: &str) -> TestResponse {
    app.delete(&format!("/api/v1/date-plans/{plan}/picks/{pick}"))
        .bearer(token)
        .send()
        .await
}

async fn confirm(app: &TestApp, token: &str, plan: &str, body: &Value) -> TestResponse {
    app.post(&format!("/api/v1/date-plans/{plan}/confirm"))
        .bearer(token)
        .json(body)
        .send()
        .await
}

/// `GET /api/v1/date-plans/{id}`; panics unless 200.
async fn detail(app: &TestApp, token: &str, plan: &str) -> Value {
    let res = app
        .get(&format!("/api/v1/date-plans/{plan}"))
        .bearer(token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res.body
}

fn items(plan: &Value) -> &Vec<Value> {
    plan["items"]
        .as_array()
        .unwrap_or_else(|| panic!("no items: {plan}"))
}

fn last(plan: &Value) -> &Value {
    items(plan)
        .last()
        .unwrap_or_else(|| panic!("no lines: {plan}"))
}

fn error_code(res: &TestResponse) -> &str {
    res.body["error"]["code"].as_str().unwrap_or("")
}

fn field_codes(res: &TestResponse, field: &str) -> Value {
    res.body["error"]["fields"][field].clone()
}

fn assert_error(res: &TestResponse, status: StatusCode, code: &str, what: &str) {
    assert_eq!(res.status, status, "{what}: {}", res.text);
    assert_eq!(error_code(res), code, "{what}: {}", res.text);
}

fn assert_no_store(res: &TestResponse, what: &str) {
    assert_eq!(
        res.headers
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("no-store"),
        "{what}"
    );
}

/// No user id of the couple appears anywhere in a response (P43).
fn assert_no_user_ids(c: &Couple, res: &TestResponse, what: &str) {
    for id in [c.an.id, c.binh.id, c.chi.id] {
        assert!(
            !res.text.contains(&id.to_string()),
            "{what} leaks a user id: {}",
            res.text
        );
    }
}

fn keys(value: &Value) -> BTreeSet<String> {
    value
        .as_object()
        .unwrap_or_else(|| panic!("not an object: {value}"))
        .keys()
        .cloned()
        .collect()
}

// ------------------------------------------------------------- chat lines

#[sqlx::test]
async fn both_partners_add_cards_quick_replies_and_custom_places(pool: PgPool) {
    let c = couple(pool).await;
    let cafe = place(&c.pool, "Cà phê Mây", false).await;
    let plan = plan(&c.app, &c.an.token, "together").await;

    let card = add_item(&c.app, &c.an.token, &plan, &json!({ "place_id": cafe })).await;
    assert_eq!(card.status, StatusCode::CREATED, "{}", card.text);
    assert_no_store(&card, "POST items");
    assert_no_user_ids(&c, &card, "card");
    let expected: BTreeSet<String> = ITEM_KEYS.iter().map(|k| (*k).to_owned()).collect();
    assert_eq!(keys(&card.body), expected, "{}", card.text);
    assert_eq!(card.body["seq"], 1);
    assert_eq!(card.body["kind"], "place");
    assert_eq!(card.body["author"], "me");
    assert_eq!(card.body["place"]["id"], cafe.to_string());
    assert_eq!(card.body["place"]["name"], "Cà phê Mây");
    assert_eq!(card.body["place"]["available"], true);
    assert_eq!(card.body["custom"], Value::Null);
    assert_eq!(card.body["quick_code"], Value::Null);
    assert_eq!(card.body["system_code"], Value::Null);

    let reply = add_item(&c.app, &c.binh.token, &plan, &quick("too_far")).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.text);
    assert_eq!(reply.body["seq"], 2);
    assert_eq!(reply.body["kind"], "quick_reply");
    assert_eq!(reply.body["author"], "me");
    assert_eq!(reply.body["quick_code"], "too_far");
    assert_eq!(reply.body["place"], Value::Null);

    // Custom text is cleaned like other user text (DECISIONS #26).
    let own = add_item(
        &c.app,
        &c.binh.token,
        &plan,
        &custom("  Quán\n nhà   bà Tư ", "12  Lê Lợi"),
    )
    .await;
    assert_eq!(own.status, StatusCode::CREATED, "{}", own.text);
    assert_eq!(own.body["seq"], 3);
    assert_eq!(own.body["kind"], "place");
    assert_eq!(own.body["place"], Value::Null);
    assert_eq!(
        own.body["custom"],
        json!({ "name": "Quán nhà bà Tư", "address": "12 Lê Lợi" })
    );
    assert_no_user_ids(&c, &own, "custom");

    // Each partner reads the authors from their own side.
    let an_view = detail(&c.app, &c.an.token, &plan).await;
    let binh_view = detail(&c.app, &c.binh.token, &plan).await;
    let authors =
        |plan: &Value| -> Vec<Value> { items(plan).iter().map(|i| i["author"].clone()).collect() };
    assert_eq!(
        authors(&an_view),
        [json!("me"), json!("partner"), json!("partner")]
    );
    assert_eq!(
        authors(&binh_view),
        [json!("partner"), json!("me"), json!("me")]
    );
    let seqs: Vec<Value> = items(&an_view).iter().map(|i| i["seq"].clone()).collect();
    assert_eq!(seqs, [json!(1), json!(2), json!(3)]);
    assert_eq!(items(&an_view)[0]["id"], card.body["id"]);
    assert_eq!(an_view["pending_pick"], Value::Null);
    assert_eq!(an_view["confirmed_item_id"], Value::Null);
}

#[sqlx::test]
async fn quick_reply_only_accepts_known_codes(pool: PgPool) {
    let c = couple(pool).await;
    let cafe = place(&c.pool, "Cà phê Mây", false).await;
    let plan = plan(&c.app, &c.an.token, "together").await;

    let codes = [
        "too_far",
        "too_pricey",
        "somewhere_else",
        "looks_good",
        "let_me_look",
        "next_time",
    ];
    for code in codes {
        let res = add_item(&c.app, &c.an.token, &plan, &quick(code)).await;
        assert_eq!(res.status, StatusCode::CREATED, "{code}: {}", res.text);
        assert_eq!(res.body["quick_code"], code);
    }

    // Unknown codes: only the fixed list exists, there is no free text.
    for code in ["hello", "TOO_FAR", "too far", ""] {
        let res = add_item(&c.app, &c.an.token, &plan, &quick(code)).await;
        assert_error(
            &res,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_error",
            code,
        );
        assert_eq!(
            field_codes(&res, "quick_code"),
            json!(["invalid"]),
            "{}",
            res.text
        );
    }

    // Exactly one shape per line.
    for body in [
        json!({}),
        json!({ "quick_code": "too_far", "place_id": cafe }),
        json!({ "quick_code": "too_far", "custom_name": "Nhà", "custom_address": "1 A" }),
        json!({ "place_id": cafe, "custom_name": "Nhà", "custom_address": "1 A" }),
    ] {
        let res = add_item(&c.app, &c.an.token, &plan, &body).await;
        assert_error(
            &res,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_error",
            &body.to_string(),
        );
        assert_eq!(
            field_codes(&res, "content"),
            json!(["exactly_one"]),
            "{}",
            res.text
        );
    }
    // Custom places need both fields, within their lengths.
    let res = add_item(&c.app, &c.an.token, &plan, &json!({ "custom_name": "Nhà" })).await;
    assert_error(
        &res,
        StatusCode::UNPROCESSABLE_ENTITY,
        "validation_error",
        "no address",
    );
    assert_eq!(
        field_codes(&res, "custom_address"),
        json!(["required"]),
        "{}",
        res.text
    );
    let res = add_item(&c.app, &c.an.token, &plan, &custom(&"a".repeat(101), " ")).await;
    assert_error(
        &res,
        StatusCode::UNPROCESSABLE_ENTITY,
        "validation_error",
        "too long",
    );
    assert_eq!(
        field_codes(&res, "custom_name"),
        json!(["too_long"]),
        "{}",
        res.text
    );
    assert_eq!(
        field_codes(&res, "custom_address"),
        json!(["required"]),
        "{}",
        res.text
    );

    // Free text has no field to go into: unknown fields and wrong types are
    // malformed bodies.
    for body in [
        json!({ "text": "Đi Đà Lạt không?" }),
        json!({ "quick_code": 5 }),
        json!({ "place_id": "not-a-uuid" }),
    ] {
        let res = add_item(&c.app, &c.an.token, &plan, &body).await;
        assert_error(
            &res,
            StatusCode::BAD_REQUEST,
            "invalid_json",
            &body.to_string(),
        );
    }

    assert_eq!(
        items(&detail(&c.app, &c.an.token, &plan).await).len(),
        codes.len()
    );
}

// ------------------------------------------------------------------ picks

#[sqlx::test]
async fn concurrent_picks_create_exactly_one_pending(pool: PgPool) {
    let c = couple(pool).await;
    let plan = plan(&c.app, &c.an.token, "together").await;
    let mine = item_id(&c.app, &c.an.token, &plan, &custom("Quán An", "1 A")).await;
    let his = item_id(&c.app, &c.binh.token, &plan, &custom("Quán Bình", "2 B")).await;

    let (a, b) = tokio::join!(
        propose(&c.app, &c.an.token, &plan, &mine),
        propose(&c.app, &c.binh.token, &plan, &his),
    );
    let mut statuses = [a.status, b.status];
    statuses.sort();
    assert_eq!(
        statuses,
        [StatusCode::CREATED, StatusCode::CONFLICT],
        "{} / {}",
        a.text,
        b.text
    );
    let (won, lost) = if a.status == StatusCode::CREATED {
        (&a, &b)
    } else {
        (&b, &a)
    };
    assert_eq!(error_code(lost), "pick_pending", "{}", lost.text);
    assert_eq!(won.body["proposed_by"], "me", "{}", won.text);

    let pending: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM date_plan_picks WHERE plan_id = $1::uuid AND status = 'pending'",
    )
    .bind(&plan)
    .fetch_one(&c.pool)
    .await
    .expect("count picks");
    assert_eq!(pending, 1);
    let view = detail(&c.app, &c.an.token, &plan).await;
    assert_eq!(view["pending_pick"]["id"], won.body["id"], "{view}");

    // Any further proposal waits for an answer, also on the same card.
    for (token, item) in [
        (&c.an.token, &mine),
        (&c.binh.token, &his),
        (&c.an.token, &his),
    ] {
        let res = propose(&c.app, token, &plan, item).await;
        assert_error(&res, StatusCode::CONFLICT, "pick_pending", "third pick");
    }
}

#[sqlx::test]
async fn partner_accepts_and_both_see_confirmed_place(pool: PgPool) {
    let c = couple(pool).await;
    let cafe = place(&c.pool, "Cà phê Mây", false).await;
    let plan = plan(&c.app, &c.an.token, "together").await;
    let card = item_id(&c.app, &c.an.token, &plan, &json!({ "place_id": cafe })).await;

    let proposed = propose(&c.app, &c.an.token, &plan, &card).await;
    assert_eq!(proposed.status, StatusCode::CREATED, "{}", proposed.text);
    assert_no_store(&proposed, "POST picks");
    assert_no_user_ids(&c, &proposed, "pick");
    let pick_keys: BTreeSet<String> = ["id", "item_id", "proposed_by"]
        .iter()
        .map(|k| (*k).to_owned())
        .collect();
    assert_eq!(keys(&proposed.body), pick_keys, "{}", proposed.text);
    assert_eq!(proposed.body["item_id"], card);
    assert_eq!(proposed.body["proposed_by"], "me");
    let pick = proposed.body["id"].as_str().expect("id").to_owned();

    // Only the partner answers.
    let res = respond(&c.app, &c.an.token, &plan, &pick, true).await;
    assert_error(
        &res,
        StatusCode::FORBIDDEN,
        "not_your_turn",
        "An answers herself",
    );
    let res = respond(&c.app, &c.an.token, &plan, &pick, false).await;
    assert_error(
        &res,
        StatusCode::FORBIDDEN,
        "not_your_turn",
        "An declines herself",
    );

    let accepted = respond(&c.app, &c.binh.token, &plan, &pick, true).await;
    assert_eq!(accepted.status, StatusCode::OK, "{}", accepted.text);
    assert_no_store(&accepted, "respond");
    assert_no_user_ids(&c, &accepted, "respond");
    assert_eq!(accepted.body["id"], plan);
    assert_eq!(accepted.body["confirmed_item_id"], card);
    assert_eq!(accepted.body["pending_pick"], Value::Null);
    // "Chốt kèo!" by the one who accepted.
    assert_eq!(last(&accepted.body)["system_code"], "confirmed");
    assert_eq!(last(&accepted.body)["author"], "me");

    let an_view = detail(&c.app, &c.an.token, &plan).await;
    assert_eq!(an_view["confirmed_item_id"], card);
    assert_eq!(an_view["pending_pick"], Value::Null);
    assert_eq!(last(&an_view)["system_code"], "confirmed");
    assert_eq!(last(&an_view)["author"], "partner");

    // The pick is answered: answering again finds nothing.
    let res = respond(&c.app, &c.binh.token, &plan, &pick, true).await;
    assert_error(&res, StatusCode::NOT_FOUND, "not_found", "answered twice");
    let res = respond(
        &c.app,
        &c.binh.token,
        &plan,
        &Uuid::new_v4().to_string(),
        true,
    )
    .await;
    assert_error(&res, StatusCode::NOT_FOUND, "not_found", "unknown pick");
    let res = respond(&c.app, &c.binh.token, &plan, "not-a-uuid", true).await;
    assert_error(
        &res,
        StatusCode::NOT_FOUND,
        "not_found",
        "malformed pick id",
    );
}

#[sqlx::test]
async fn partner_declines_and_a_new_pick_is_allowed(pool: PgPool) {
    let c = couple(pool).await;
    let plan = plan(&c.app, &c.an.token, "together").await;
    let first = item_id(&c.app, &c.an.token, &plan, &custom("Quán Một", "1 A")).await;
    let second = item_id(&c.app, &c.binh.token, &plan, &custom("Quán Hai", "2 B")).await;

    // A first round is confirmed.
    let pick = pick_id(&c.app, &c.an.token, &plan, &first).await;
    let res = respond(&c.app, &c.binh.token, &plan, &pick, true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);

    // "Chọn lại": Bình proposes another card, An declines.
    let again = pick_id(&c.app, &c.binh.token, &plan, &second).await;
    let declined = respond(&c.app, &c.an.token, &plan, &again, false).await;
    assert_eq!(declined.status, StatusCode::OK, "{}", declined.text);
    // The earlier place stays until a new round is accepted.
    assert_eq!(declined.body["confirmed_item_id"], first);
    assert_eq!(declined.body["pending_pick"], Value::Null);
    assert_eq!(last(&declined.body)["system_code"], "pick_declined");
    assert_eq!(last(&declined.body)["author"], "me");
    let binh_view = detail(&c.app, &c.binh.token, &plan).await;
    assert_eq!(last(&binh_view)["system_code"], "pick_declined");
    assert_eq!(last(&binh_view)["author"], "partner");

    // The declined pick is over; both may pick again.
    let res = respond(&c.app, &c.an.token, &plan, &again, true).await;
    assert_error(&res, StatusCode::NOT_FOUND, "not_found", "declined pick");
    let third = pick_id(&c.app, &c.an.token, &plan, &second).await;
    let accepted = respond(&c.app, &c.binh.token, &plan, &third, true).await;
    assert_eq!(accepted.status, StatusCode::OK, "{}", accepted.text);
    assert_eq!(accepted.body["confirmed_item_id"], second);
}

#[sqlx::test]
async fn proposer_withdraws_pending_pick(pool: PgPool) {
    let c = couple(pool).await;
    let plan = plan(&c.app, &c.an.token, "together").await;
    let card = item_id(&c.app, &c.an.token, &plan, &custom("Quán An", "1 A")).await;
    let pick = pick_id(&c.app, &c.an.token, &plan, &card).await;

    // Only the proposer withdraws.
    let res = withdraw(&c.app, &c.binh.token, &plan, &pick).await;
    assert_error(
        &res,
        StatusCode::FORBIDDEN,
        "not_your_turn",
        "Bình withdraws",
    );
    assert_eq!(
        detail(&c.app, &c.an.token, &plan).await["pending_pick"]["id"],
        pick
    );

    let res = withdraw(&c.app, &c.an.token, &plan, &pick).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    assert_no_store(&res, "DELETE pick");
    let an_view = detail(&c.app, &c.an.token, &plan).await;
    assert_eq!(an_view["pending_pick"], Value::Null);
    assert_eq!(last(&an_view)["system_code"], "pick_withdrawn");
    assert_eq!(last(&an_view)["author"], "me");
    let binh_view = detail(&c.app, &c.binh.token, &plan).await;
    assert_eq!(last(&binh_view)["author"], "partner");
    let lines = items(&an_view).len();

    // Not pending any more: 204 again, nothing added (idempotent). Bình
    // gets the same: there is nothing left to withdraw.
    for (token, pick) in [
        (&c.an.token, pick.clone()),
        (&c.binh.token, pick.clone()),
        (&c.an.token, Uuid::new_v4().to_string()),
    ] {
        let res = withdraw(&c.app, token, &plan, &pick).await;
        assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    }
    assert_eq!(
        items(&detail(&c.app, &c.an.token, &plan).await).len(),
        lines
    );
    let res = respond(&c.app, &c.binh.token, &plan, &pick, true).await;
    assert_error(&res, StatusCode::NOT_FOUND, "not_found", "withdrawn pick");

    // A new pick is allowed.
    let res = propose(&c.app, &c.binh.token, &plan, &card).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
}

#[sqlx::test]
async fn pick_of_another_plan_is_not_found_in_this_plan(pool: PgPool) {
    // Both partners see both plans; a pick id only works with its own plan.
    let c = couple(pool).await;
    let x = plan(&c.app, &c.an.token, "together").await;
    let y = plan(&c.app, &c.an.token, "together").await;
    let card = item_id(&c.app, &c.an.token, &x, &custom("Quán An", "1 A")).await;
    let pick = pick_id(&c.app, &c.an.token, &x, &card).await;
    let y_lines = items(&detail(&c.app, &c.an.token, &y).await).len();

    let res = respond(&c.app, &c.binh.token, &y, &pick, true).await;
    assert_error(
        &res,
        StatusCode::NOT_FOUND,
        "not_found",
        "respond via plan y",
    );
    let res = withdraw(&c.app, &c.an.token, &y, &pick).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);

    // The pick of plan x is still pending and plan y did not change.
    let x_view = detail(&c.app, &c.binh.token, &x).await;
    assert_eq!(
        x_view["pending_pick"],
        json!({ "id": pick, "item_id": card, "proposed_by": "partner" })
    );
    assert_eq!(x_view["confirmed_item_id"], Value::Null);
    let y_view = detail(&c.app, &c.an.token, &y).await;
    assert_eq!(y_view["pending_pick"], Value::Null);
    assert_eq!(y_view["confirmed_item_id"], Value::Null);
    assert_eq!(items(&y_view).len(), y_lines);
}

#[sqlx::test]
async fn pending_pick_survives_until_partner_opens_plan(pool: PgPool) {
    let c = couple(pool).await;
    let plan = plan(&c.app, &c.an.token, "together").await;
    let card = item_id(&c.app, &c.an.token, &plan, &custom("Quán An", "1 A")).await;
    let pick = pick_id(&c.app, &c.an.token, &plan, &card).await;
    assert_eq!(
        detail(&c.app, &c.an.token, &plan).await["pending_pick"],
        json!({ "id": pick, "item_id": card, "proposed_by": "me" })
    );

    // Bình does not open the app for a day.
    c.app.clock.advance(Duration::days(1));
    let binh = sign_in(&c.app, "binh@example.com").await;
    for _ in 0..2 {
        // Opening the plan is not an answer: it stays pending.
        let view = detail(&c.app, &binh, &plan).await;
        assert_eq!(
            view["pending_pick"],
            json!({ "id": pick, "item_id": card, "proposed_by": "partner" }),
            "{view}"
        );
        assert_eq!(view["confirmed_item_id"], Value::Null);
    }
    let res = respond(&c.app, &binh, &plan, &pick, true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["confirmed_item_id"], card);
}

#[sqlx::test]
async fn hidden_place_card_shows_unavailable_and_cannot_be_picked(pool: PgPool) {
    let c = couple(pool).await;
    let cafe = place(&c.pool, "Cà phê Mây", false).await;
    let park = place(&c.pool, "Công viên Gió", false).await;
    let closed = place(&c.pool, "Đã Ẩn", true).await;
    let plan = plan(&c.app, &c.an.token, "together").await;
    let cafe_card = item_id(&c.app, &c.an.token, &plan, &json!({ "place_id": cafe })).await;
    let park_card = item_id(&c.app, &c.binh.token, &plan, &json!({ "place_id": park })).await;

    hide(&c.pool, cafe).await;
    // The card stays, dimmed (P35).
    let view = detail(&c.app, &c.binh.token, &plan).await;
    assert_eq!(items(&view)[0]["id"], cafe_card);
    assert_eq!(items(&view)[0]["place"]["name"], "Cà phê Mây");
    assert_eq!(items(&view)[0]["place"]["available"], false);
    assert_eq!(items(&view)[1]["place"]["available"], true);

    let res = propose(&c.app, &c.binh.token, &plan, &cafe_card).await;
    assert_error(
        &res,
        StatusCode::CONFLICT,
        "place_unavailable",
        "hidden card",
    );
    for place_id in [cafe, closed, Uuid::new_v4()] {
        let res = add_item(&c.app, &c.an.token, &plan, &json!({ "place_id": place_id })).await;
        assert_error(
            &res,
            StatusCode::CONFLICT,
            "place_unavailable",
            "hidden or unknown place",
        );
    }

    // A place hidden while its pick waits cannot be accepted; the pick stays.
    let pick = pick_id(&c.app, &c.an.token, &plan, &park_card).await;
    hide(&c.pool, park).await;
    let res = respond(&c.app, &c.binh.token, &plan, &pick, true).await;
    assert_error(
        &res,
        StatusCode::CONFLICT,
        "place_unavailable",
        "accept hidden",
    );
    let view = detail(&c.app, &c.binh.token, &plan).await;
    assert_eq!(view["pending_pick"]["id"], pick);
    assert_eq!(view["confirmed_item_id"], Value::Null);
    // Declining it still works.
    let res = respond(&c.app, &c.binh.token, &plan, &pick, false).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);

    // Lines that are not place cards, or not in this plan, cannot be picked.
    let reply = item_id(&c.app, &c.an.token, &plan, &quick("looks_good")).await;
    let other_plan = plan_for(&c, "together").await;
    let elsewhere = item_id(
        &c.app,
        &c.an.token,
        &other_plan,
        &custom("Quán Khác", "3 C"),
    )
    .await;
    for item in [reply, elsewhere, Uuid::new_v4().to_string()] {
        let res = propose(&c.app, &c.an.token, &plan, &item).await;
        assert_error(
            &res,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_error",
            "not a card",
        );
        assert_eq!(
            field_codes(&res, "item_id"),
            json!(["invalid"]),
            "{}",
            res.text
        );
    }
}

async fn plan_for(c: &Couple, mode: &str) -> String {
    plan(&c.app, &c.an.token, mode).await
}

// ----------------------------------------------------------------- limits

#[sqlx::test]
async fn item_cap_and_rate_limit(pool: PgPool) {
    let c = couple(pool).await;
    let plan = plan(&c.app, &c.an.token, "together").await;

    // 60 additions and picks per person in 10 minutes (P35, P44).
    // Attempts 1-58: a card and 57 quick replies; 59: a pick.
    let card = item_id(&c.app, &c.an.token, &plan, &custom("Quán An", "1 A")).await;
    for n in 2..59 {
        let res = add_item(&c.app, &c.an.token, &plan, &quick("let_me_look")).await;
        assert_eq!(res.status, StatusCode::CREATED, "line {n}: {}", res.text);
    }
    let pick = pick_id(&c.app, &c.an.token, &plan, &card).await;
    let res = withdraw(&c.app, &c.an.token, &plan, &pick).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    // Withdrawing is not counted: this is the 60th attempt.
    let res = add_item(&c.app, &c.an.token, &plan, &quick("let_me_look")).await;
    assert_eq!(res.status, StatusCode::CREATED, "60th: {}", res.text);
    let lines = items(&detail(&c.app, &c.an.token, &plan).await).len();

    // The 61st, of any kind, is refused before anything else is checked,
    // an invalid body included.
    for body in [quick("too_far"), quick("hello"), json!({})] {
        let res = add_item(&c.app, &c.an.token, &plan, &body).await;
        assert_error(
            &res,
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limited",
            &body.to_string(),
        );
        let retry_after: u64 = res.headers[header::RETRY_AFTER]
            .to_str()
            .expect("ascii")
            .parse()
            .expect("seconds");
        assert!((1..=600).contains(&retry_after), "{retry_after}");
    }
    let res = propose(&c.app, &c.an.token, &plan, &card).await;
    assert_error(&res, StatusCode::TOO_MANY_REQUESTS, "rate_limited", "pick");
    let view = detail(&c.app, &c.an.token, &plan).await;
    assert_eq!(items(&view).len(), lines, "nothing was written");
    assert_eq!(view["pending_pick"], Value::Null);

    // Bình has his own counter; An may still answer him (answers are not
    // counted, DECISIONS #41).
    let pick = pick_id(&c.app, &c.binh.token, &plan, &card).await;
    let res = respond(&c.app, &c.an.token, &plan, &pick, true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);

    // Ten minutes later An may write again.
    c.app
        .clock
        .advance(Duration::minutes(10) + Duration::seconds(1));
    let res = add_item(&c.app, &c.an.token, &plan, &quick("too_far")).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);

    // At most 300 lines per plan (P35).
    let full = plan_for(&c, "together").await;
    sqlx::query(
        r#"INSERT INTO date_plan_items (plan_id, seq, kind, author_id, quick_code, created_at)
           SELECT $1::uuid, n, 'quick_reply', $2, 'too_far', now()
           FROM generate_series(1, 299) AS n"#,
    )
    .bind(&full)
    .bind(c.binh.id)
    .execute(&c.pool)
    .await
    .expect("fill the chat");
    let last_card = item_id(&c.app, &c.an.token, &full, &custom("Quán Cuối", "9 Z")).await;
    for (token, body) in [
        (&c.an.token, quick("too_far")),
        (&c.binh.token, custom("Quán Thừa", "1 A")),
    ] {
        let res = add_item(&c.app, token, &full, &body).await;
        assert_error(&res, StatusCode::CONFLICT, "limit_reached", "line 301");
    }
    // Answers still add their system line beyond the cap.
    let pick = pick_id(&c.app, &c.an.token, &full, &last_card).await;
    let res = respond(&c.app, &c.binh.token, &full, &pick, false).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(items(&res.body).len(), 301);
    assert_eq!(last(&res.body)["system_code"], "pick_declined");
}

// ------------------------------------------------------- surprise plans

#[sqlx::test]
async fn surprise_plan_has_no_chat_but_can_confirm(pool: PgPool) {
    let c = couple(pool).await;
    let cafe = place(&c.pool, "Cà phê Mây", false).await;
    let closed = place(&c.pool, "Đã Ẩn", true).await;
    let surprise = plan(&c.app, &c.an.token, "surprise").await;
    let together = plan(&c.app, &c.an.token, "together").await;
    let some_id = Uuid::new_v4().to_string();

    // No chat on a surprise plan.
    let res = add_item(&c.app, &c.an.token, &surprise, &quick("too_far")).await;
    assert_error(&res, StatusCode::CONFLICT, "wrong_mode", "items");
    let res = propose(&c.app, &c.an.token, &surprise, &some_id).await;
    assert_error(&res, StatusCode::CONFLICT, "wrong_mode", "picks");
    let res = respond(&c.app, &c.an.token, &surprise, &some_id, true).await;
    assert_error(&res, StatusCode::CONFLICT, "wrong_mode", "respond");
    let res = withdraw(&c.app, &c.an.token, &surprise, &some_id).await;
    assert_error(&res, StatusCode::CONFLICT, "wrong_mode", "withdraw");
    // And no direct confirm on a together plan.
    let res = confirm(&c.app, &c.an.token, &together, &json!({ "place_id": cafe })).await;
    assert_error(&res, StatusCode::CONFLICT, "wrong_mode", "confirm together");

    // Bình never learns the surprise plan exists: 404 everywhere.
    for res in [
        add_item(&c.app, &c.binh.token, &surprise, &quick("too_far")).await,
        propose(&c.app, &c.binh.token, &surprise, &some_id).await,
        respond(&c.app, &c.binh.token, &surprise, &some_id, true).await,
        withdraw(&c.app, &c.binh.token, &surprise, &some_id).await,
        confirm(
            &c.app,
            &c.binh.token,
            &surprise,
            &json!({ "place_id": cafe }),
        )
        .await,
        confirm(&c.app, &c.binh.token, &surprise, &json!({})).await,
    ] {
        assert_error(
            &res,
            StatusCode::NOT_FOUND,
            "not_found",
            "Bình on the surprise",
        );
    }

    // The creator chooses a place directly (P36).
    let confirmed = confirm(&c.app, &c.an.token, &surprise, &json!({ "place_id": cafe })).await;
    assert_eq!(confirmed.status, StatusCode::OK, "{}", confirmed.text);
    assert_no_store(&confirmed, "confirm");
    assert_no_user_ids(&c, &confirmed, "confirm");
    let lines = items(&confirmed.body);
    assert_eq!(lines.len(), 1, "{}", confirmed.text);
    assert_eq!(lines[0]["kind"], "place");
    assert_eq!(lines[0]["author"], "me");
    assert_eq!(lines[0]["place"]["id"], cafe.to_string());
    assert_eq!(confirmed.body["confirmed_item_id"], lines[0]["id"]);
    assert_eq!(confirmed.body["pending_pick"], Value::Null);

    // Choosing again (a custom place) replaces the confirmed line.
    let again = confirm(
        &c.app,
        &c.an.token,
        &surprise,
        &custom("Nhà Bí Mật", "7 Hẻm"),
    )
    .await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.text);
    let lines = items(&again.body);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[1]["custom"]["name"], "Nhà Bí Mật");
    assert_eq!(again.body["confirmed_item_id"], lines[1]["id"]);
    assert_eq!(
        detail(&c.app, &c.an.token, &surprise).await["confirmed_item_id"],
        lines[1]["id"]
    );

    // Places only, exactly one shape, a visible place.
    let res = confirm(
        &c.app,
        &c.an.token,
        &surprise,
        &json!({ "place_id": closed }),
    )
    .await;
    assert_error(
        &res,
        StatusCode::CONFLICT,
        "place_unavailable",
        "hidden place",
    );
    for body in [
        json!({}),
        json!({ "place_id": cafe, "custom_name": "Nhà", "custom_address": "1 A" }),
    ] {
        let res = confirm(&c.app, &c.an.token, &surprise, &body).await;
        assert_error(
            &res,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validation_error",
            &body.to_string(),
        );
        assert_eq!(
            field_codes(&res, "content"),
            json!(["exactly_one"]),
            "{}",
            res.text
        );
    }
    let res = confirm(&c.app, &c.an.token, &surprise, &quick("too_far")).await;
    assert_error(&res, StatusCode::BAD_REQUEST, "invalid_json", "quick reply");
    assert_eq!(
        items(&detail(&c.app, &c.an.token, &surprise).await).len(),
        2
    );
}

// ---------------------------------------------------------- permissions

#[sqlx::test]
async fn strangers_and_admins_get_not_found_on_a_together_plan(pool: PgPool) {
    let c = couple(pool).await;
    let dan = user(&c.app, "dan@example.com").await;
    let plan = plan(&c.app, &c.an.token, "together").await;
    let card = item_id(&c.app, &c.an.token, &plan, &custom("Quán An", "1 A")).await;
    let pick = pick_id(&c.app, &c.an.token, &plan, &card).await;
    let before = detail(&c.app, &c.an.token, &plan).await;

    for (who, token) in [("Chi (admin)", &c.chi.token), ("Dan", &dan.token)] {
        for res in [
            add_item(&c.app, token, &plan, &quick("too_far")).await,
            add_item(&c.app, token, &plan, &json!({})).await,
            propose(&c.app, token, &plan, &card).await,
            respond(&c.app, token, &plan, &pick, true).await,
            withdraw(&c.app, token, &plan, &pick).await,
            confirm(&c.app, token, &plan, &custom("Nhà", "1 A")).await,
        ] {
            assert_error(&res, StatusCode::NOT_FOUND, "not_found", who);
        }
    }
    assert_eq!(detail(&c.app, &c.an.token, &plan).await, before);
}

#[sqlx::test]
async fn chat_on_a_closed_plan_is_plan_closed(pool: PgPool) {
    let c = couple(pool).await;
    let plan = plan(&c.app, &c.an.token, "together").await;
    let card = item_id(&c.app, &c.an.token, &plan, &custom("Quán An", "1 A")).await;
    let pick = pick_id(&c.app, &c.an.token, &plan, &card).await;
    let res = c
        .app
        .delete(&format!("/api/v1/date-plans/{plan}"))
        .bearer(&c.binh.token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);

    for res in [
        add_item(&c.app, &c.an.token, &plan, &quick("too_far")).await,
        propose(&c.app, &c.an.token, &plan, &card).await,
        respond(&c.app, &c.binh.token, &plan, &pick, true).await,
        withdraw(&c.app, &c.an.token, &plan, &pick).await,
    ] {
        assert_error(&res, StatusCode::CONFLICT, "plan_closed", "cancelled plan");
    }
}

// --------------------------------------------------------------- privacy

#[sqlx::test]
async fn custom_place_text_is_not_logged(pool: PgPool) {
    let c = couple(pool).await;
    let together = plan(&c.app, &c.an.token, "together").await;
    let surprise = plan(&c.app, &c.an.token, "surprise").await;
    let logs = CapturedLogs::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(logs.clone())
        .with_ansi(false)
        .with_max_level(tracing::Level::TRACE)
        .finish();

    let (added, too_long, confirmed) = {
        // `#[sqlx::test]` runs on a current-thread runtime: the guard covers
        // every request below.
        let _guard = tracing::subscriber::set_default(subscriber);
        (
            add_item(
                &c.app,
                &c.an.token,
                &together,
                &custom("CANARYNAME Quán Mật", "CANARYADDR 9 Hẻm"),
            )
            .await,
            add_item(
                &c.app,
                &c.an.token,
                &together,
                &custom(&format!("CANARYLONG{}", "a".repeat(120)), "CANARYADDR2"),
            )
            .await,
            confirm(
                &c.app,
                &c.an.token,
                &surprise,
                &custom("CANARYSURPRISE Nhà", "CANARYSADDR 7 Hẻm"),
            )
            .await,
        )
    };

    assert_eq!(added.status, StatusCode::CREATED, "{}", added.text);
    assert_eq!(
        too_long.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        too_long.text
    );
    assert_eq!(confirmed.status, StatusCode::OK, "{}", confirmed.text);
    let logged = logs.text();
    assert!(
        logged.contains("/items"),
        "the requests were logged: {logged}"
    );
    assert!(
        logged.contains("/confirm"),
        "the requests were logged: {logged}"
    );
    for needle in [
        "CANARYNAME",
        "CANARYADDR",
        "CANARYLONG",
        "CANARYSURPRISE",
        "CANARYSADDR",
    ] {
        assert!(!logged.contains(needle), "log leaks `{needle}`: {logged}");
    }
}
