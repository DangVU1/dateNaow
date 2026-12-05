//! The private nickname each partner gives the other (plan 3 Task 10,
//! DECISIONS #34): stored in the caller's own `couple_members` row, shown
//! only to its author (`GET /couple`, `partner_label` of a together plan),
//! cleared on unlinking and never carried over to a new couple.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::common::{TestApp, TestResponse};

const PASSWORD: &str = "correct horse battery";
const COUPLE: &str = "/api/v1/couple";
const NICKNAME: &str = "/api/v1/couple/partner-nickname";
const PLANS: &str = "/api/v1/date-plans";

/// A registered user: access token and id.
struct User {
    token: String,
    id: Uuid,
}

async fn register(app: &TestApp, pool: &PgPool, email: &str) -> User {
    let res = app.register(email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    let token = res.body["access_token"]
        .as_str()
        .expect("access_token is a string")
        .to_owned();
    let id = sqlx::query_scalar::<_, Uuid>("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_one(pool)
        .await
        .expect("user id");
    User { token, id }
}

async fn put_nickname(app: &TestApp, user: &User, nickname: Value) -> TestResponse {
    app.put(NICKNAME)
        .bearer(&user.token)
        .json(&json!({ "nickname": nickname }))
        .send()
        .await
}

/// `PUT` that must succeed; returns the `linked` body.
async fn set_nickname(app: &TestApp, user: &User, nickname: Value) -> Value {
    let res = put_nickname(app, user, nickname).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["status"], "linked", "{}", res.text);
    res.body
}

async fn couple(app: &TestApp, user: &User) -> TestResponse {
    let res = app.get(COUPLE).bearer(&user.token).send().await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res
}

async fn unlink(app: &TestApp, user: &User) {
    let res = app.delete(COUPLE).bearer(&user.token).send().await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
}

/// `partner_nickname` of every `couple_members` row of `user`, active or
/// not, oldest couple first.
async fn stored_nicknames(pool: &PgPool, user: &User) -> Vec<Option<String>> {
    sqlx::query_scalar::<_, Option<String>>(
        r#"SELECT m.partner_nickname FROM couple_members m
           JOIN couples c ON c.id = m.couple_id
           WHERE m.user_id = $1 ORDER BY c.linked_at, c.id"#,
    )
    .bind(user.id)
    .fetch_all(pool)
    .await
    .expect("couple_members rows")
}

async fn create_plan(app: &TestApp, user: &User, body: Value) -> String {
    let res = app.post(PLANS).bearer(&user.token).json(&body).send().await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["id"].as_str().expect("plan id").to_owned()
}

async fn together_plan(app: &TestApp, user: &User) -> String {
    create_plan(
        app,
        user,
        json!({
            "mode": "together",
            "starts_at": "2026-12-20T12:00:00Z",
            "outing_budget_vnd": 500000
        }),
    )
    .await
}

async fn partner_label(app: &TestApp, user: &User, plan_id: &str) -> Value {
    let res = app
        .get(&format!("{PLANS}/{plan_id}"))
        .bearer(&user.token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res.body["partner_label"].clone()
}

fn assert_error(res: &TestResponse, status: StatusCode, code: &str) {
    assert_eq!(res.status, status, "{}", res.text);
    assert_eq!(res.body["error"]["code"], code, "{}", res.text);
}

#[sqlx::test]
async fn each_partner_sets_own_nickname_and_never_sees_the_others(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let binh = register(&app, &pool, "binh@example.com").await;
    app.link(&an.token, &binh.token).await;

    // Before anyone sets one, both see `null`.
    for user in [&an, &binh] {
        let res = couple(&app, user).await;
        assert_eq!(res.body["partner_nickname"], Value::Null, "{}", res.text);
    }

    // The answer is the same `linked` shape as `GET /couple`, cleaned.
    let body = set_nickname(&app, &an, json!("  Gấu\t\u{200B}con  ")).await;
    assert_eq!(body["partner_nickname"], "Gấu con");
    assert_eq!(body["partner_email"], "binh@example.com");
    assert_eq!(body["anniversary_on"], Value::Null);
    assert!(body["linked_at"].is_string(), "{body}");
    assert_eq!(couple(&app, &an).await.body, body);

    // Bình never sees An's nickname for him.
    let res = couple(&app, &binh).await;
    assert_eq!(res.body["partner_nickname"], Value::Null, "{}", res.text);
    assert!(!res.text.contains("Gấu"), "{}", res.text);

    let body = set_nickname(&app, &binh, json!("Mèo")).await;
    assert_eq!(body["partner_nickname"], "Mèo");
    assert_eq!(body["partner_email"], "an@example.com");

    let an_view = couple(&app, &an).await;
    assert_eq!(an_view.body["partner_nickname"], "Gấu con");
    assert!(!an_view.text.contains("Mèo"), "{}", an_view.text);
    let binh_view = couple(&app, &binh).await;
    assert_eq!(binh_view.body["partner_nickname"], "Mèo");
    assert!(!binh_view.text.contains("Gấu"), "{}", binh_view.text);

    // Each one is stored in the author's own row.
    assert_eq!(
        stored_nicknames(&pool, &an).await,
        [Some("Gấu con".to_owned())]
    );
    assert_eq!(
        stored_nicknames(&pool, &binh).await,
        [Some("Mèo".to_owned())]
    );

    // `null`, "" and whitespace only all clear it; the partner's stays.
    for cleared in [json!(null), json!(""), json!(" \u{FEFF} \n")] {
        set_nickname(&app, &an, json!("Gấu")).await;
        let body = set_nickname(&app, &an, cleared.clone()).await;
        assert_eq!(body["partner_nickname"], Value::Null, "{cleared}");
        assert_eq!(stored_nicknames(&pool, &an).await, [None], "{cleared}");
    }
    assert_eq!(couple(&app, &binh).await.body["partner_nickname"], "Mèo");
}

#[sqlx::test]
async fn nickname_shows_on_plan_detail_for_its_author_only(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let binh = register(&app, &pool, "binh@example.com").await;
    app.link(&an.token, &binh.token).await;
    let together = together_plan(&app, &an).await;
    let surprise = create_plan(
        &app,
        &an,
        json!({
            "mode": "surprise",
            "starts_at": "2026-12-21T12:00:00Z",
            "outing_budget_vnd": 500000
        }),
    )
    .await;

    // No nickname yet: `null`, and the app shows "Người ấy".
    assert_eq!(partner_label(&app, &an, &together).await, Value::Null);
    assert_eq!(partner_label(&app, &binh, &together).await, Value::Null);

    set_nickname(&app, &an, json!("Gấu")).await;
    assert_eq!(partner_label(&app, &an, &together).await, "Gấu");
    // Bình reads the same plan and never gets An's nickname.
    let res = app
        .get(&format!("{PLANS}/{together}"))
        .bearer(&binh.token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["partner_label"], Value::Null, "{}", res.text);
    assert!(!res.text.contains("Gấu"), "{}", res.text);

    set_nickname(&app, &binh, json!("Mèo")).await;
    assert_eq!(partner_label(&app, &binh, &together).await, "Mèo");
    assert_eq!(partner_label(&app, &an, &together).await, "Gấu");

    // A surprise plan has no partner label, even for its creator.
    assert_eq!(partner_label(&app, &an, &surprise).await, Value::Null);
}

/// Every response that returns a plan carries the same `partner_label` as
/// `GET`, so the chat bar does not flicker to "Người ấy" after a write.
#[sqlx::test]
async fn nickname_shows_on_plan_mutation_responses(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let binh = register(&app, &pool, "binh@example.com").await;
    app.link(&an.token, &binh.token).await;
    set_nickname(&app, &an, json!("Gấu")).await;
    set_nickname(&app, &binh, json!("Mèo")).await;

    let created = app
        .post(PLANS)
        .bearer(&an.token)
        .json(&json!({
            "mode": "together",
            "starts_at": "2026-12-20T12:00:00Z",
            "outing_budget_vnd": 500000
        }))
        .send()
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    assert_eq!(created.body["partner_label"], "Gấu", "{}", created.text);
    let plan = created.body["id"].as_str().expect("plan id").to_owned();

    // Each partner's PATCH answers with that partner's own nickname.
    for (user, budget, label, other) in [(&an, 600000, "Gấu", "Mèo"), (&binh, 700000, "Mèo", "Gấu")]
    {
        let res = app
            .patch(&format!("{PLANS}/{plan}"))
            .bearer(&user.token)
            .json(&json!({ "outing_budget_vnd": budget }))
            .send()
            .await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.text);
        assert_eq!(res.body["outing_budget_vnd"], budget, "{}", res.text);
        assert_eq!(res.body["partner_label"], label, "{}", res.text);
        assert!(!res.text.contains(other), "{}", res.text);
    }

    // A surprise plan's create answer has none.
    let surprise = app
        .post(PLANS)
        .bearer(&an.token)
        .json(&json!({
            "mode": "surprise",
            "starts_at": "2026-12-21T12:00:00Z",
            "outing_budget_vnd": 500000
        }))
        .send()
        .await;
    assert_eq!(surprise.status, StatusCode::CREATED, "{}", surprise.text);
    assert_eq!(
        surprise.body["partner_label"],
        Value::Null,
        "{}",
        surprise.text
    );
}

#[sqlx::test]
async fn nickname_is_gone_after_relinking(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let binh = register(&app, &pool, "binh@example.com").await;
    let cuong = register(&app, &pool, "cuong@example.com").await;

    app.link(&an.token, &binh.token).await;
    set_nickname(&app, &an, json!("Gấu")).await;
    set_nickname(&app, &binh, json!("Mèo")).await;
    let old_plan = together_plan(&app, &an).await;
    assert_eq!(partner_label(&app, &an, &old_plan).await, "Gấu");

    // Unlinking clears both nicknames from the kept membership rows.
    unlink(&app, &binh).await;
    assert_eq!(stored_nicknames(&pool, &an).await, [None]);
    assert_eq!(stored_nicknames(&pool, &binh).await, [None]);
    // The old plan stays readable as history, without the nickname.
    assert_eq!(partner_label(&app, &an, &old_plan).await, Value::Null);

    // Linking again with the same person starts without nicknames.
    app.link(&an.token, &binh.token).await;
    for user in [&an, &binh] {
        let res = couple(&app, user).await;
        assert_eq!(res.body["status"], "linked", "{}", res.text);
        assert_eq!(res.body["partner_nickname"], Value::Null, "{}", res.text);
    }
    // A nickname in the new couple is not shown on a plan of the old one.
    set_nickname(&app, &an, json!("Gấu mới")).await;
    assert_eq!(partner_label(&app, &an, &old_plan).await, Value::Null);
    let new_plan = together_plan(&app, &an).await;
    assert_eq!(partner_label(&app, &an, &new_plan).await, "Gấu mới");

    // Nor with someone else.
    unlink(&app, &an).await;
    app.link(&an.token, &cuong.token).await;
    let res = couple(&app, &an).await;
    assert_eq!(res.body["partner_email"], "cuong@example.com");
    assert_eq!(res.body["partner_nickname"], Value::Null, "{}", res.text);
    set_nickname(&app, &an, json!("Cún")).await;
    assert_eq!(partner_label(&app, &an, &old_plan).await, Value::Null);
    assert_eq!(partner_label(&app, &an, &new_plan).await, Value::Null);
    assert_eq!(
        stored_nicknames(&pool, &an).await,
        [None, None, Some("Cún".to_owned())]
    );
}

#[sqlx::test]
async fn nickname_requires_couple_and_length(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let binh = register(&app, &pool, "binh@example.com").await;

    // No token.
    let res = app
        .put(NICKNAME)
        .json(&json!({ "nickname": "Gấu" }))
        .send()
        .await;
    assert_error(&res, StatusCode::UNAUTHORIZED, "unauthorized");

    // Not in a couple: 404, whatever the value.
    for nickname in [json!("Gấu"), json!(null)] {
        let res = put_nickname(&app, &an, nickname).await;
        assert_error(&res, StatusCode::NOT_FOUND, "not_found");
    }

    app.link(&an.token, &binh.token).await;

    // 30 characters after cleaning, counted in characters, not bytes.
    let max = "ữ".repeat(30);
    let body = set_nickname(&app, &an, json!(max)).await;
    assert_eq!(body["partner_nickname"], max.as_str());
    // NFD input is composed before counting: 90 code points, 30 characters.
    let nfd = "u\u{031B}\u{0303}".repeat(30);
    let body = set_nickname(&app, &an, json!(nfd)).await;
    assert_eq!(body["partner_nickname"], max.as_str());
    // Spaces that are trimmed do not count.
    let body = set_nickname(&app, &an, json!(format!("   {max}   "))).await;
    assert_eq!(body["partner_nickname"], max.as_str());

    // 31 characters: 422, and the stored nickname is unchanged.
    let res = put_nickname(&app, &an, json!("ữ".repeat(31))).await;
    assert_error(&res, StatusCode::UNPROCESSABLE_ENTITY, "validation_error");
    assert_eq!(
        res.body["error"]["fields"],
        json!({ "nickname": ["too_long"] })
    );
    assert_eq!(
        couple(&app, &an).await.body["partner_nickname"],
        max.as_str()
    );

    // Missing field, wrong type, unknown field.
    let missing = app
        .put(NICKNAME)
        .bearer(&an.token)
        .json(&json!({}))
        .send()
        .await;
    assert_error(
        &missing,
        StatusCode::UNPROCESSABLE_ENTITY,
        "validation_error",
    );
    assert_eq!(
        missing.body["error"]["fields"],
        json!({ "nickname": ["required"] })
    );
    for body in [
        json!({ "nickname": 7 }),
        json!({ "nickname": "Gấu", "user_id": binh.id }),
    ] {
        let res = app.put(NICKNAME).bearer(&an.token).json(&body).send().await;
        assert_error(&res, StatusCode::BAD_REQUEST, "invalid_json");
    }
    // None of the rejected requests touched Bình's row.
    assert_eq!(stored_nicknames(&pool, &binh).await, [None]);

    // After unlinking there is no couple to name the partner in.
    unlink(&app, &an).await;
    let res = put_nickname(&app, &an, json!("Gấu")).await;
    assert_error(&res, StatusCode::NOT_FOUND, "not_found");
}
