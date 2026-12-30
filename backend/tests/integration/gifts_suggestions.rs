//! Gift suggestion API (plan 4 Task 6, P49, P52-P54, P59, P63; Review Focus
//! 1-4): `GET /api/v1/gifts/occasions`, `PUT /api/v1/gifts/budget`,
//! `POST /api/v1/gifts/suggestion` and `POST /api/v1/gifts/answer`.
//!
//! The giver never sees the partner's wish text, wish ids or scores; the
//! recipient's answers never change because of gift actions; budgets stay
//! with their owner; the partner's surprise plan answers 404 on every gift
//! route. The `TestApp` clock starts at 2026-11-25T09:00:00Z (Vietnam day
//! 2026-11-25, 16:00).

use std::time::Duration as StdDuration;

use axum::http::{StatusCode, header};
use chrono::Duration;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::users::domain::{Email, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use datenaow::shared::actor::Role;

use crate::common::ws::{open, spawn_server};
use crate::common::{TestApp, TestResponse};

const PASSWORD: &str = "correct horse battery";
const CANARY_WISH: &str = "CANARYGIFTWISH rất muốn nến thơm 300k";
const OCCASIONS: &str = "/api/v1/gifts/occasions";
const BUDGET: &str = "/api/v1/gifts/budget";
const SUGGESTION: &str = "/api/v1/gifts/suggestion";
const ANSWER: &str = "/api/v1/gifts/answer";
/// The Vietnam day of the `TestApp` clock.
const TODAY: &str = "casual-2026-11-25";
const VALENTINE: &str = "valentine-2027-02-14";

/// A signed-in user: access token and id.
struct User {
    token: String,
    id: Uuid,
}

async fn register(app: &TestApp, email: &str) -> User {
    let res = app.register(email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    User {
        token: res.body["access_token"]
            .as_str()
            .expect("access_token")
            .to_owned(),
        id: res.body["user"]["id"]
            .as_str()
            .expect("user id")
            .parse()
            .expect("uuid"),
    }
}

/// Signs in again, e.g. after the fake clock moved past the access token's
/// lifetime (15 minutes).
async fn login(app: &TestApp, email: &str) -> User {
    let res = app
        .post("/api/v1/auth/login")
        .json(&json!({ "email": email, "password": PASSWORD }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    User {
        token: res.body["access_token"]
            .as_str()
            .expect("access_token")
            .to_owned(),
        id: res.body["user"]["id"]
            .as_str()
            .expect("user id")
            .parse()
            .expect("uuid"),
    }
}

async fn make_admin(pool: &PgPool, email: &str) {
    let promoted = PgUserRepository::new(pool.clone())
        .set_role(&Email::parse(email).expect("email"), Role::Admin)
        .await
        .expect("set_role runs");
    assert!(promoted);
}

async fn post_created(app: &TestApp, user: &User, path: &str, body: Value) -> String {
    let res = app.post(path).bearer(&user.token).json(&body).send().await;
    assert_eq!(res.status, StatusCode::CREATED, "{path}: {}", res.text);
    res.body["id"].as_str().expect("id").to_owned()
}

async fn wish(app: &TestApp, user: &User, body: &str) -> String {
    post_created(app, user, "/api/v1/wishes", json!({ "body": body })).await
}

async fn note(app: &TestApp, user: &User, body: &str) {
    post_created(app, user, "/api/v1/partner-notes", json!({ "body": body })).await;
}

/// A plan of `user`; `mode` is `together` or `surprise`.
async fn plan(app: &TestApp, user: &User, mode: &str, starts_at: &str) -> String {
    let mut body = json!({
        "mode": mode,
        "starts_at": starts_at,
        "outing_budget_vnd": 500_000
    });
    if mode == "surprise" {
        body["partner_area"] = json!("Quận 1");
    }
    post_created(app, user, "/api/v1/date-plans", body).await
}

/// A visible gift idea, seeded straight into the catalogue table.
async fn idea(
    pool: &PgPool,
    name: &str,
    gift_type: Option<&str>,
    price: (i64, i64),
    tags: &[&str],
    occasions: &[&str],
) {
    let tags: Vec<String> = tags.iter().map(|t| (*t).to_owned()).collect();
    let occasions: Vec<String> = occasions.iter().map(|o| (*o).to_owned()).collect();
    sqlx::query(
        r#"INSERT INTO gift_ideas
             (name, gift_type, price_min_vnd, price_max_vnd, tags, occasions, search_text)
           VALUES ($1, $2, $3, $4, $5, $6, lower($1))"#,
    )
    .bind(name)
    .bind(gift_type)
    .bind(price.0)
    .bind(price.1)
    .bind(&tags)
    .bind(&occasions)
    .execute(pool)
    .await
    .expect("insert idea");
}

async fn put_budget(app: &TestApp, user: &User, occasion: &str, amount: Value) -> TestResponse {
    app.put(BUDGET)
        .bearer(&user.token)
        .json(&json!({ "occasion": occasion, "amount_vnd": amount }))
        .send()
        .await
}

async fn set_budget(app: &TestApp, user: &User, occasion: &str, amount: i64) {
    let res = put_budget(app, user, occasion, json!(amount)).await;
    assert_eq!(res.status, StatusCode::OK, "{occasion}: {}", res.text);
    assert_eq!(res.body, json!({ "amount_vnd": amount }));
}

async fn suggest(app: &TestApp, user: &User, occasion: &str, restart: bool) -> TestResponse {
    app.post(SUGGESTION)
        .bearer(&user.token)
        .json(&json!({ "occasion": occasion, "restart": restart }))
        .send()
        .await
}

/// The suggestion of a 200 answer (`Value::Null` for none).
async fn suggestion(app: &TestApp, user: &User, occasion: &str, restart: bool) -> Value {
    let res = suggest(app, user, occasion, restart).await;
    assert_eq!(res.status, StatusCode::OK, "{occasion}: {}", res.text);
    res.body["suggestion"].clone()
}

fn gift_name(suggestion: &Value) -> &str {
    suggestion["gift_name"]
        .as_str()
        .unwrap_or_else(|| panic!("no gift: {suggestion}"))
}

async fn answer(app: &TestApp, user: &User, occasion: &str, answer: &str) -> TestResponse {
    app.post(ANSWER)
        .bearer(&user.token)
        .json(&json!({ "occasion": occasion, "answer": answer }))
        .send()
        .await
}

async fn get_json(app: &TestApp, user: &User, path: &str) -> Value {
    let res = app.get(path).bearer(&user.token).send().await;
    assert_eq!(res.status, StatusCode::OK, "{path}: {}", res.text);
    res.body
}

async fn occasions(app: &TestApp, user: &User) -> Vec<Value> {
    get_json(app, user, OCCASIONS).await["items"]
        .as_array()
        .expect("items")
        .clone()
}

fn occasion_row<'a>(items: &'a [Value], key: &str) -> &'a Value {
    items
        .iter()
        .find(|item| item["key"] == key)
        .unwrap_or_else(|| panic!("no {key} in {items:?}"))
}

fn assert_error(res: &TestResponse, status: StatusCode, code: &str) {
    assert_eq!(res.status, status, "{}", res.text);
    assert_eq!(res.body["error"]["code"], code, "{}", res.text);
}

/// The object's keys, sorted.
fn keys(value: &Value) -> Vec<String> {
    let mut keys: Vec<String> = value
        .as_object()
        .unwrap_or_else(|| panic!("not an object: {value}"))
        .keys()
        .cloned()
        .collect();
    keys.sort();
    keys
}

#[sqlx::test]
async fn linked_giver_gets_a_wish_based_suggestion_without_wish_text(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    app.link(&an.token, &binh.token).await;
    let wish_id = wish(&app, &binh, CANARY_WISH).await;
    note(&app, &an, "thích thư giãn").await;
    set_budget(&app, &an, TODAY, 500_000).await;

    let res = suggest(&app, &an, TODAY, true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let suggestion = &res.body["suggestion"];
    // Very wanted (+3) beats the liked tag (+2): the main reason (P55).
    assert_eq!(
        *suggestion,
        json!({
            "gift_name": "Nến thơm",
            "price": { "min_vnd": 300_000, "max_vnd": 300_000 },
            "reason": { "kind": "very_wanted", "tag": null }
        })
    );
    // Exactly these fields: no wish id, idea id, source or score (P59).
    assert_eq!(keys(&res.body), ["suggestion"]);
    assert_eq!(keys(suggestion), ["gift_name", "price", "reason"]);
    let text = res.text.to_lowercase();
    for needle in [
        "canarygiftwish",
        "rất muốn",
        wish_id.as_str(),
        "score",
        "source",
        "wish",
        "idea",
    ] {
        assert!(!text.contains(needle), "`{needle}` in {}", res.text);
    }

    // Bình asking for An gets nothing of An's (An wrote no wish), and
    // never his own wish back.
    set_budget(&app, &binh, TODAY, 500_000).await;
    assert_eq!(suggestion_for(&app, &binh).await, Value::Null);
}

async fn suggestion_for(app: &TestApp, user: &User) -> Value {
    suggestion(app, user, TODAY, true).await
}

#[sqlx::test]
async fn unlinked_giver_gets_catalogue_ideas(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let chi = register(&app, "chi@example.com").await;
    // A stranger's wish never counts.
    wish(&app, &chi, "rất muốn son 150k").await;
    note(&app, &an, "thích thư giãn").await;
    idea(
        &pool,
        "Hộp nến thơm handmade",
        Some("Nến thơm"),
        (200_000, 400_000),
        &["thư giãn"],
        &["birthday", "valentine"],
    )
    .await;
    idea(
        &pool,
        "Son lì",
        Some("Son"),
        (100_000, 200_000),
        &["làm đẹp"],
        &[],
    )
    .await;
    set_budget(&app, &an, TODAY, 500_000).await;

    // Liked tag +2 and price 400k ≥ 80 % of 500k +1: the box of candles.
    let first = suggestion(&app, &an, TODAY, true).await;
    assert_eq!(
        first,
        json!({
            "gift_name": "Hộp nến thơm handmade",
            "price": { "min_vnd": 200_000, "max_vnd": 400_000 },
            "reason": { "kind": "liked_tag", "tag": "thư giãn" }
        })
    );
    let second = suggestion(&app, &an, TODAY, false).await;
    assert_eq!(gift_name(&second), "Son lì");
    assert_eq!(
        second["reason"],
        json!({ "kind": "budget_fit", "tag": null })
    );
    assert_eq!(suggestion(&app, &an, TODAY, false).await, Value::Null);
}

#[sqlx::test]
async fn next_suggestion_skips_shown_and_restart_starts_over(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    // Prices 450k, 420k and 100k under a 500k budget: the first two get
    // the price criterion, closest to the budget first.
    idea(&pool, "Món A", None, (450_000, 450_000), &[], &[]).await;
    idea(&pool, "Món B", None, (420_000, 420_000), &[], &[]).await;
    idea(&pool, "Món C", None, (100_000, 100_000), &[], &[]).await;
    idea(&pool, "Món quá giá", None, (600_000, 700_000), &[], &[]).await;
    set_budget(&app, &an, TODAY, 500_000).await;

    let mut seen = Vec::new();
    seen.push(gift_name(&suggestion(&app, &an, TODAY, true).await).to_owned());
    for _ in 0..2 {
        seen.push(gift_name(&suggestion(&app, &an, TODAY, false).await).to_owned());
    }
    assert_eq!(seen, ["Món A", "Món B", "Món C"]);
    assert_eq!(suggestion(&app, &an, TODAY, false).await, Value::Null);
    // Missing `restart` means "the next one".
    let res = app
        .post(SUGGESTION)
        .bearer(&an.token)
        .json(&json!({ "occasion": TODAY }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["suggestion"], Value::Null);

    assert_eq!(
        gift_name(&suggestion(&app, &an, TODAY, true).await),
        "Món A"
    );
    assert_eq!(
        gift_name(&suggestion(&app, &an, TODAY, false).await),
        "Món B"
    );

    // A lower budget changes the ranking; restart starts from its top.
    set_budget(&app, &an, TODAY, 150_000).await;
    assert_eq!(
        gift_name(&suggestion(&app, &an, TODAY, true).await),
        "Món C"
    );
    // Budget 0: nothing fits.
    set_budget(&app, &an, TODAY, 0).await;
    assert_eq!(suggestion(&app, &an, TODAY, true).await, Value::Null);
}

#[sqlx::test]
async fn chosen_gift_gets_minus_3_at_the_next_occasion(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    app.link(&an.token, &binh.token).await;
    // Very wanted +3 (300k < 400k: no price point); 450k ≥ 400k: +1.
    wish(&app, &binh, "rất muốn nến thơm 300k").await;
    wish(&app, &binh, "muốn son 450k").await;
    set_budget(&app, &an, VALENTINE, 500_000).await;
    set_budget(&app, &an, TODAY, 500_000).await;

    assert_eq!(
        gift_name(&suggestion(&app, &an, VALENTINE, true).await),
        "Nến thơm"
    );

    // Chosen today: at Valentine the candles drop to 3 - 3 = 0 < 1.
    assert_eq!(
        gift_name(&suggestion(&app, &an, TODAY, true).await),
        "Nến thơm"
    );
    let res = answer(&app, &an, TODAY, "chosen").await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);

    let first = suggestion(&app, &an, VALENTINE, true).await;
    assert_eq!(gift_name(&first), "Son");
    assert_eq!(
        first["reason"],
        json!({ "kind": "budget_fit", "tag": null })
    );
    assert_eq!(
        gift_name(&suggestion(&app, &an, VALENTINE, false).await),
        "Nến thơm"
    );
    // The occasion where it was chosen keeps it on top (only other
    // occasions get the penalty).
    assert_eq!(
        gift_name(&suggestion(&app, &an, TODAY, true).await),
        "Nến thơm"
    );
}

#[sqlx::test]
async fn plan_budget_set_through_gifts_is_the_plan_gift_budget(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    app.link(&an.token, &binh.token).await;
    let together = plan(&app, &an, "together", "2027-01-20T11:00:00Z").await;
    let key = format!("plan-{together}");
    let path = format!("/api/v1/date-plans/{together}");

    set_budget(&app, &an, &key, 300_000).await;
    assert_eq!(
        get_json(&app, &an, &path).await["my_gift_budget_vnd"],
        300_000
    );
    // Bình sees his own (none), never An's.
    let seen_by_binh = get_json(&app, &binh, &path).await;
    assert_eq!(seen_by_binh["my_gift_budget_vnd"], Value::Null);
    assert!(
        !seen_by_binh.to_string().contains("300000"),
        "{seen_by_binh}"
    );
    // No occasion row holds a plan budget (P58).
    let rows: i64 =
        sqlx::query_scalar("SELECT count(*) FROM gift_occasions WHERE budget_vnd IS NOT NULL")
            .fetch_one(&pool)
            .await
            .expect("count");
    assert_eq!(rows, 0);

    // A calendar key on the day of a plan goes to that plan (P49).
    let valentine_plan = plan(&app, &an, "surprise", "2027-02-14T12:00:00Z").await;
    set_budget(&app, &an, VALENTINE, 450_000).await;
    let valentine_path = format!("/api/v1/date-plans/{valentine_plan}");
    assert_eq!(
        get_json(&app, &an, &valentine_path).await["my_gift_budget_vnd"],
        450_000
    );
    let items = occasions(&app, &an).await;
    assert_eq!(occasion_row(&items, VALENTINE)["my_budget_vnd"], 450_000);
    let rows: i64 =
        sqlx::query_scalar("SELECT count(*) FROM gift_occasions WHERE budget_vnd IS NOT NULL")
            .fetch_one(&pool)
            .await
            .expect("count");
    assert_eq!(rows, 0);

    // Same validation and deletion as the plan route.
    let res = put_budget(&app, &an, &key, json!(100_000_001)).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.text);
    assert_eq!(
        res.body["error"]["fields"]["amount_vnd"],
        json!(["out_of_range"])
    );
    let res = put_budget(&app, &an, &key, Value::Null).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body, json!({ "amount_vnd": null }));
    assert_eq!(
        get_json(&app, &an, &path).await["my_gift_budget_vnd"],
        Value::Null
    );
    let res = app
        .put(BUDGET)
        .bearer(&an.token)
        .json(&json!({ "occasion": key }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.text);
    assert_eq!(
        res.body["error"]["fields"]["amount_vnd"],
        json!(["required"])
    );

    // A plan that has started is closed.
    app.clock.advance(Duration::days(60));
    let an = login(&app, "an@example.com").await;
    let res = put_budget(&app, &an, &key, json!(1_000)).await;
    assert_error(&res, StatusCode::CONFLICT, "plan_closed");
    let res = suggest(&app, &an, &key, true).await;
    assert_error(&res, StatusCode::CONFLICT, "plan_closed");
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
        OCCASIONS.to_owned(),
    ] {
        all.insert(path.clone(), get_json(app, binh, &path).await);
    }
    Value::Object(all)
}

#[sqlx::test]
async fn partners_view_is_unchanged_after_a_suggestion_is_chosen(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    app.link(&an.token, &binh.token).await;
    wish(&app, &binh, CANARY_WISH).await;
    wish(&app, &binh, "muốn son 450k").await;
    let together = plan(&app, &binh, "together", "2027-01-20T11:00:00Z").await;
    let key = format!("plan-{together}");
    let addr = spawn_server(app.state.clone()).await;
    let mut socket = open(addr, &together, &binh.token).await;
    let before = binh_view(&app, &binh, &together).await;

    // Every gift action An can take on the plan they share.
    set_budget(&app, &an, &key, 500_000).await;
    assert_eq!(
        gift_name(&suggestion(&app, &an, &key, true).await),
        "Nến thơm"
    );
    assert_eq!(gift_name(&suggestion(&app, &an, &key, false).await), "Son");
    let res = answer(&app, &an, &key, "chosen").await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    let res = answer(&app, &an, &key, "self").await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    let res = answer(&app, &an, &key, "chosen").await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    set_budget(&app, &an, VALENTINE, 700_000).await;
    get_json(&app, &an, OCCASIONS).await;

    // Bình's answers are exactly the same, and his plan socket stayed
    // silent (no `changed`: P63).
    let after = binh_view(&app, &binh, &together).await;
    assert_eq!(after, before);
    socket.assert_silent(StdDuration::from_millis(500)).await;
    let text = after.to_string();
    for needle in ["700000", "gift_name", "suggestion", "history", "Nến thơm"] {
        assert!(!text.contains(needle), "`{needle}` in {text}");
    }
}

#[sqlx::test]
async fn partners_surprise_plan_key_is_404_on_every_gift_route(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    let chi = register(&app, "chi@example.com").await;
    let admin = register(&app, "admin@example.com").await;
    make_admin(&pool, "admin@example.com").await;
    app.link(&an.token, &binh.token).await;
    let surprise = plan(&app, &an, "surprise", "2027-01-20T11:00:00Z").await;
    let key = format!("plan-{surprise}");
    set_budget(&app, &an, &key, 400_000).await;
    let unknown = format!("plan-{}", Uuid::new_v4());

    for (who, user) in [("Bình", &binh), ("Chi", &chi), ("admin", &admin)] {
        for key in [key.as_str(), unknown.as_str()] {
            let res = put_budget(&app, user, key, json!(1_000)).await;
            assert_eq!(
                res.status,
                StatusCode::NOT_FOUND,
                "{who} budget: {}",
                res.text
            );
            let res = suggest(&app, user, key, true).await;
            assert_eq!(
                res.status,
                StatusCode::NOT_FOUND,
                "{who} suggest: {}",
                res.text
            );
            for kind in ["chosen", "self", "none", "dismiss", "ready"] {
                let res = answer(&app, user, key, kind).await;
                assert!(
                    res.status == StatusCode::NOT_FOUND
                        || (res.status == StatusCode::UNPROCESSABLE_ENTITY
                            && matches!(kind, "dismiss" | "ready")),
                    "{who} {kind}: {}",
                    res.text
                );
                assert!(
                    !res.text.contains(surprise.as_str()),
                    "{who} {kind}: {}",
                    res.text
                );
            }
        }
    }
    // An's budget is untouched and An still gets suggestions for it.
    let detail = get_json(&app, &an, &format!("/api/v1/date-plans/{surprise}")).await;
    assert_eq!(detail["my_gift_budget_vnd"], 400_000);
    let res = suggest(&app, &an, &key, true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM gift_occasions WHERE user_id <> $1")
        .bind(an.id)
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(rows, 0, "nobody else wrote an occasion state");
}

#[sqlx::test]
async fn casual_key_only_for_today(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    set_budget(&app, &an, TODAY, 200_000).await;
    for other in [
        "casual-2026-11-24",
        "casual-2026-11-26",
        "casual-2027-11-25",
    ] {
        let res = put_budget(&app, &an, other, json!(200_000)).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{other}: {}", res.text);
        let res = suggest(&app, &an, other, true).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{other}: {}", res.text);
        let res = answer(&app, &an, other, "none").await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{other}: {}", res.text);
    }
    // 17:00 UTC is midnight in Vietnam: the next day.
    app.clock.advance(Duration::hours(8));
    let an = login(&app, "an@example.com").await;
    let res = suggest(&app, &an, TODAY, true).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.text);
    set_budget(&app, &an, "casual-2026-11-26", 200_000).await;

    // Keys that cannot be read are a validation error, not a lookup.
    for bad in [
        "",
        "casual",
        "Casual-2026-11-26",
        "birthday-2027-02-30",
        "plan-x",
    ] {
        let res = suggest(&app, &an, bad, true).await;
        assert_eq!(
            res.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{bad}: {}",
            res.text
        );
        assert_eq!(res.body["error"]["fields"]["occasion"], json!(["invalid"]));
    }
    let long = "a".repeat(61);
    let res = suggest(&app, &an, &long, true).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.text);
}

#[sqlx::test]
async fn thirty_first_suggestion_in_ten_minutes_is_429(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    set_budget(&app, &an, TODAY, 200_000).await;
    set_budget(&app, &binh, TODAY, 200_000).await;
    for n in 0..30 {
        let res = suggest(&app, &an, TODAY, n % 2 == 0).await;
        assert_eq!(res.status, StatusCode::OK, "call {n}: {}", res.text);
    }
    let res = suggest(&app, &an, TODAY, true).await;
    assert_error(&res, StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    assert!(
        res.headers.get(header::RETRY_AFTER).is_some(),
        "{:?}",
        res.headers
    );
    // Per person: Bình is not limited by An's calls. Budgets and answers
    // are not limited.
    let res = suggest(&app, &binh, TODAY, true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    set_budget(&app, &an, TODAY, 300_000).await;

    app.clock
        .advance(Duration::minutes(10) + Duration::seconds(1));
    let res = suggest(&app, &an, TODAY, true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
}

#[sqlx::test]
async fn occasions_list_is_ordered_and_ignores_gender_for_manual_asks(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    let res = app
        .patch("/api/v1/me")
        .bearer(&an.token)
        .json(&json!({ "gender": "female" }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);

    // Single, no notes: every holiday (O12(a)), nothing else.
    let items = occasions(&app, &an).await;
    let listed: Vec<&str> = items
        .iter()
        .map(|i| i["key"].as_str().expect("key"))
        .collect();
    assert_eq!(
        listed,
        [
            "christmas-2026-12-24",
            "valentine-2027-02-14",
            "womens_day-2027-03-08",
            "white_valentine-2027-03-14",
            "qixi-2027-08-08",
            "vn_womens_day-2027-10-20",
            "mens_day-2027-11-19",
        ]
    );
    assert_eq!(
        items[0],
        json!({
            "key": "christmas-2026-12-24",
            "kind": "holiday",
            "holiday": "christmas",
            "date": "2026-12-24",
            "days_left": 29,
            "my_budget_vnd": null
        })
    );

    // A birthday from An's own notes and the couple's anniversary.
    app.link(&an.token, &binh.token).await;
    let res = app
        .put("/api/v1/partner-notes/birthday")
        .bearer(&an.token)
        .json(&json!({ "day": 3, "month": 5 }))
        .send()
        .await;
    assert!(res.status.is_success(), "{}", res.text);
    let res = app
        .patch("/api/v1/couple")
        .bearer(&an.token)
        .json(&json!({ "anniversary_on": "2025-12-01" }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    set_budget(&app, &an, "birthday-2027-05-03", 600_000).await;

    let items = occasions(&app, &an).await;
    let dates: Vec<&str> = items
        .iter()
        .map(|i| i["date"].as_str().expect("date"))
        .collect();
    let mut sorted = dates.clone();
    sorted.sort();
    assert_eq!(dates, sorted, "ordered by date");
    assert_eq!(
        occasion_row(&items, "anniversary-2026-12-01"),
        &json!({
            "key": "anniversary-2026-12-01",
            "kind": "anniversary",
            "holiday": null,
            "date": "2026-12-01",
            "days_left": 6,
            "my_budget_vnd": null
        })
    );
    let birthday = occasion_row(&items, "birthday-2027-05-03");
    assert_eq!(birthday["kind"], "birthday");
    assert_eq!(birthday["my_budget_vnd"], 600_000);
    assert_eq!(items.len(), 9);

    // Bình's list has the anniversary but not An's birthday or budget.
    let binh_items = occasions(&app, &binh).await;
    assert!(
        binh_items
            .iter()
            .any(|i| i["key"] == "anniversary-2026-12-01")
    );
    assert!(!binh_items.iter().any(|i| i["kind"] == "birthday"));
    assert!(binh_items.iter().all(|i| i["my_budget_vnd"].is_null()));

    // A birthday key that is not the one in An's notes is unknown.
    let res = suggest(&app, &an, "birthday-2027-05-04", true).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.text);
    let res = put_budget(&app, &binh, "birthday-2027-05-03", json!(1_000)).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.text);
}

#[sqlx::test]
async fn routes_require_token_and_are_no_store(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let answer_body = json!({ "occasion": TODAY, "answer": "none" });
    for signed_in in [false, true] {
        let mut requests = vec![
            ("GET", app.get(OCCASIONS)),
            (
                "PUT",
                app.put(BUDGET)
                    .json(&json!({ "occasion": TODAY, "amount_vnd": 1_000 })),
            ),
            (
                "POST",
                app.post(SUGGESTION)
                    .json(&json!({ "occasion": TODAY, "restart": true })),
            ),
            ("POST", app.post(ANSWER).json(&answer_body)),
        ];
        if signed_in {
            requests = requests
                .into_iter()
                .map(|(method, req)| (method, req.bearer(&an.token)))
                .collect();
        }
        for (method, req) in requests {
            let res = req.send().await;
            if signed_in {
                assert!(res.status.is_success(), "{method}: {}", res.text);
            } else {
                assert_error(&res, StatusCode::UNAUTHORIZED, "unauthorized");
            }
            assert_eq!(
                res.headers
                    .get(header::CACHE_CONTROL)
                    .map(|v| v.to_str().ok()),
                Some(Some("no-store")),
                "{method} signed_in={signed_in}"
            );
        }
    }
    // Unknown fields are refused like everywhere else.
    let res = app
        .post(SUGGESTION)
        .bearer(&an.token)
        .json(&json!({ "occasion": TODAY, "restart": true, "plan_id": "x" }))
        .send()
        .await;
    assert_error(&res, StatusCode::BAD_REQUEST, "invalid_json");
}

#[sqlx::test]
async fn two_plans_on_a_holiday_pick_the_earliest(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    app.link(&an.token, &binh.token).await;
    // Bình's together plan at 19:00 and An's surprise plan at 12:00 (VN),
    // both on Valentine's day.
    let together = plan(&app, &binh, "together", "2027-02-14T12:00:00Z").await;
    let surprise = plan(&app, &an, "surprise", "2027-02-14T05:00:00Z").await;
    set_budget(&app, &an, &format!("plan-{together}"), 700_000).await;
    set_budget(&app, &an, &format!("plan-{surprise}"), 200_000).await;

    let items = occasions(&app, &an).await;
    assert_eq!(occasion_row(&items, VALENTINE)["my_budget_vnd"], 200_000);
    set_budget(&app, &an, VALENTINE, 333_000).await;
    let budget_of = |id: String| {
        let app = &app;
        let an = &an;
        async move {
            get_json(app, an, &format!("/api/v1/date-plans/{id}")).await["my_gift_budget_vnd"]
                .clone()
        }
    };
    assert_eq!(budget_of(surprise.clone()).await, 333_000);
    assert_eq!(budget_of(together.clone()).await, 700_000);
    // Bình does not see An's surprise plan: his Valentine is the together
    // plan, with his own budget (none yet).
    let binh_items = occasions(&app, &binh).await;
    assert_eq!(
        occasion_row(&binh_items, VALENTINE)["my_budget_vnd"],
        Value::Null
    );
    set_budget(&app, &binh, VALENTINE, 111_000).await;
    let seen_by_binh = get_json(&app, &binh, &format!("/api/v1/date-plans/{together}")).await;
    assert_eq!(seen_by_binh["my_gift_budget_vnd"], 111_000);

    // Same start time: the lower id wins.
    let first = plan(&app, &an, "surprise", "2027-03-14T05:00:00Z").await;
    let second = plan(&app, &an, "surprise", "2027-03-14T05:00:00Z").await;
    let (low, high) = if first < second {
        (first, second)
    } else {
        (second, first)
    };
    set_budget(&app, &an, "white_valentine-2027-03-14", 444_000).await;
    assert_eq!(budget_of(low).await, 444_000);
    assert_eq!(budget_of(high).await, Value::Null);
}

#[sqlx::test]
async fn answers_follow_the_occasion_kind(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    idea(&pool, "Món A", None, (100_000, 100_000), &[], &[]).await;
    let surprise = plan(&app, &an, "surprise", "2027-01-20T11:00:00Z").await;
    let plan_key = format!("plan-{surprise}");

    // "Chốt" needs a gift being shown.
    let res = answer(&app, &an, TODAY, "chosen").await;
    assert_error(&res, StatusCode::CONFLICT, "no_suggestion");
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM gift_history")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(rows, 0);
    // A suggestion needs a budget first.
    let res = suggest(&app, &an, TODAY, true).await;
    assert_error(&res, StatusCode::CONFLICT, "budget_required");
    let res = suggest(&app, &an, &plan_key, true).await;
    assert_error(&res, StatusCode::CONFLICT, "budget_required");

    // "Không" and "Sẵn sàng rồi" answer reminders: calendar occasions only.
    for key in [TODAY, plan_key.as_str()] {
        for kind in ["dismiss", "ready"] {
            let res = answer(&app, &an, key, kind).await;
            assert_eq!(
                res.status,
                StatusCode::UNPROCESSABLE_ENTITY,
                "{key} {kind}: {}",
                res.text
            );
            assert_eq!(res.body["error"]["fields"]["answer"], json!(["invalid"]));
        }
    }
    for kind in ["dismiss", "ready", "none", "self"] {
        let res = answer(&app, &an, VALENTINE, kind).await;
        assert_eq!(res.status, StatusCode::NO_CONTENT, "{kind}: {}", res.text);
    }
    let res = answer(&app, &an, VALENTINE, "maybe").await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.text);
    assert_eq!(
        res.body["error"]["fields"]["answer"],
        json!(["invalid_choice"])
    );

    // "Ready" never replaces a gift that was chosen (nor its history).
    set_budget(&app, &an, VALENTINE, 200_000).await;
    assert_eq!(
        gift_name(&suggestion(&app, &an, VALENTINE, true).await),
        "Món A"
    );
    let res = answer(&app, &an, VALENTINE, "chosen").await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    let res = answer(&app, &an, VALENTINE, "ready").await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    let (answer_code, history): (Option<String>, i64) = sqlx::query_as(
        r#"SELECT o.answer, (SELECT count(*) FROM gift_history)
           FROM gift_occasions o WHERE o.user_id = $1 AND o.occasion_key = $2"#,
    )
    .bind(an.id)
    .bind(VALENTINE)
    .fetch_one(&pool)
    .await
    .expect("state");
    assert_eq!(answer_code.as_deref(), Some("chosen"));
    assert_eq!(history, 1);

    // A plan occasion takes "chosen", "self" and "none".
    set_budget(&app, &an, &plan_key, 200_000).await;
    assert_eq!(
        gift_name(&suggestion(&app, &an, &plan_key, true).await),
        "Món A"
    );
    for kind in ["chosen", "self", "none"] {
        let res = answer(&app, &an, &plan_key, kind).await;
        assert_eq!(res.status, StatusCode::NO_CONTENT, "{kind}: {}", res.text);
    }
}

/// Review of Task 6: "Gợi ý quà" (restart) in which nothing fits ends the
/// round, so "Chốt món này" cannot choose the gift shown before.
#[sqlx::test]
async fn restart_with_nothing_fitting_clears_the_round(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    idea(&pool, "Món A", None, (450_000, 450_000), &[], &[]).await;
    set_budget(&app, &an, TODAY, 500_000).await;
    assert_eq!(
        gift_name(&suggestion(&app, &an, TODAY, true).await),
        "Món A"
    );

    set_budget(&app, &an, TODAY, 100_000).await;
    assert_eq!(suggestion(&app, &an, TODAY, true).await, Value::Null);
    let res = answer(&app, &an, TODAY, "chosen").await;
    assert_error(&res, StatusCode::CONFLICT, "no_suggestion");
    let (shown, current): (Vec<String>, Option<String>) =
        sqlx::query_as("SELECT shown_keys, current_key FROM gift_occasions WHERE user_id = $1")
            .bind(an.id)
            .fetch_one(&pool)
            .await
            .expect("state");
    assert!(shown.is_empty(), "{shown:?}");
    assert_eq!(current, None);
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM gift_history")
        .fetch_one(&pool)
        .await
        .expect("count");
    assert_eq!(rows, 0);

    // "Gợi ý khác" with nothing left keeps the gift shown last.
    set_budget(&app, &an, TODAY, 500_000).await;
    assert_eq!(
        gift_name(&suggestion(&app, &an, TODAY, true).await),
        "Món A"
    );
    assert_eq!(suggestion(&app, &an, TODAY, false).await, Value::Null);
    let res = answer(&app, &an, TODAY, "chosen").await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
}

/// Review of Task 6 (P49: one evening is one occasion): a gift chosen
/// under the holiday's key, before a plan was made for that evening, is
/// not "chosen at another occasion" for the plan, and choosing again under
/// the plan replaces it.
#[sqlx::test]
async fn a_plan_and_the_holiday_on_its_day_are_one_occasion_for_history(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    let binh = register(&app, "binh@example.com").await;
    app.link(&an.token, &binh.token).await;
    // Very wanted 3 vs price 1: with the repeat penalty (-3) the order
    // would flip.
    wish(&app, &binh, "rất muốn nến thơm 300k").await;
    wish(&app, &binh, "muốn son 450k").await;
    set_budget(&app, &an, VALENTINE, 500_000).await;
    assert_eq!(
        gift_name(&suggestion(&app, &an, VALENTINE, true).await),
        "Nến thơm"
    );
    let res = answer(&app, &an, VALENTINE, "chosen").await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);

    // A plan on 14/2 (19:00 in Vietnam): Valentine is now this plan.
    let evening = plan(&app, &an, "surprise", "2027-02-14T12:00:00Z").await;
    let key = format!("plan-{evening}");
    set_budget(&app, &an, &key, 500_000).await;
    assert_eq!(
        gift_name(&suggestion(&app, &an, &key, true).await),
        "Nến thơm"
    );
    assert_eq!(
        gift_name(&suggestion(&app, &an, VALENTINE, true).await),
        "Nến thơm"
    );

    // Choosing under the plan replaces the choice under the holiday's key.
    let res = answer(&app, &an, &key, "chosen").await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    let rows: Vec<String> =
        sqlx::query_scalar("SELECT occasion_key FROM gift_history WHERE giver_id = $1")
            .bind(an.id)
            .fetch_all(&pool)
            .await
            .expect("history");
    assert_eq!(rows, std::slice::from_ref(&key));

    // Another occasion still gets the penalty.
    set_budget(&app, &an, TODAY, 500_000).await;
    assert_eq!(gift_name(&suggestion(&app, &an, TODAY, true).await), "Son");
}

/// Two tabs ask for one more gift at the same moment, after nine were shown,
/// and the ranking changed in between: the other tab's gift is the tenth, so
/// this request finds the round full once it holds the row. It answers like
/// any finished round, never with an error.
#[sqlx::test]
async fn a_round_filled_by_another_tab_ends_instead_of_failing(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, "an@example.com").await;
    for n in 0..10 {
        idea(
            &pool,
            &format!("Món {n}"),
            None,
            (100_000, 200_000),
            &[],
            &[],
        )
        .await;
    }
    set_budget(&app, &an, TODAY, 500_000).await;
    for n in 0..9 {
        let shown = suggestion(&app, &an, TODAY, n == 0).await;
        assert!(shown.is_object(), "gift {n}: {shown}");
    }

    let mut other_tab = pool.begin().await.expect("begin");
    sqlx::query("SELECT 1 FROM gift_occasions WHERE user_id = $1 FOR UPDATE")
        .bind(an.id)
        .execute(&mut *other_tab)
        .await
        .expect("lock the occasion");
    let (res, ()) = tokio::join!(suggest(&app, &an, TODAY, false), async {
        wait_for_lock_waiter(&pool).await;
        sqlx::query(
            r#"UPDATE gift_occasions
               SET shown_keys = array_append(shown_keys, 'type:Nến thơm'),
                   current_key = 'type:Nến thơm'
               WHERE user_id = $1"#,
        )
        .bind(an.id)
        .execute(&mut *other_tab)
        .await
        .expect("show the tenth gift");
        other_tab.commit().await.expect("commit");
    });
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["suggestion"], Value::Null, "{}", res.text);

    // The gift the other tab shows stays the current one.
    let (shown, current): (Vec<String>, Option<String>) =
        sqlx::query_as("SELECT shown_keys, current_key FROM gift_occasions WHERE user_id = $1")
            .bind(an.id)
            .fetch_one(&pool)
            .await
            .expect("read the occasion");
    assert_eq!(shown.len(), 10, "{shown:?}");
    assert_eq!(current.as_deref(), Some("type:Nến thơm"));
}

/// Waits until another backend of this test database waits on a lock.
async fn wait_for_lock_waiter(pool: &PgPool) {
    let deadline = tokio::time::Instant::now() + StdDuration::from_secs(10);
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
        if waiting >= 1 {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "no backend waits on a lock"
        );
        tokio::time::sleep(StdDuration::from_millis(10)).await;
    }
}
