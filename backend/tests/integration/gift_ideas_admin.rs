//! Admin API of the gift idea catalogue and the dictionary gift types (plan
//! 4 Task 3, P56). Every admin request re-reads the role from the database
//! (P7) and every admin use case checks it again (P29).

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::users::domain::{Email, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use datenaow::shared::actor::Role;

use crate::common::{TestApp, TestResponse};

const PASSWORD: &str = "correct horse battery";
const IDEAS: &str = "/api/v1/admin/gift-ideas";
const GIFT_TYPES: &str = "/api/v1/admin/gift-types";
const KEYWORDS: &str = "/api/v1/admin/keywords";

struct User {
    token: String,
}

async fn user(app: &TestApp, email: &str) -> User {
    let res = app.register(email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    User {
        token: res.body["access_token"]
            .as_str()
            .expect("access_token")
            .to_owned(),
    }
}

/// Registers `email` and makes it an admin (the guard reads the role from
/// the database, so the token issued as `user` works).
async fn admin(app: &TestApp, pool: &PgPool, email: &str) -> User {
    let admin = user(app, email).await;
    let changed = PgUserRepository::new(pool.clone())
        .set_role(&Email::parse(email).expect("valid email"), Role::Admin)
        .await
        .expect("set_role runs");
    assert!(changed, "user {email} exists");
    admin
}

/// A valid gift idea body.
fn idea_body(name: &str) -> Value {
    json!({
        "name": name,
        "gift_type": "Nến thơm",
        "price_min_vnd": 200000,
        "price_max_vnd": 400000,
        "tags": ["thư giãn"],
        "occasions": ["birthday"]
    })
}

async fn create(app: &TestApp, token: &str, body: &Value) -> TestResponse {
    app.post(IDEAS).bearer(token).json(body).send().await
}

/// Creates an idea and returns its id.
async fn create_ok(app: &TestApp, token: &str, body: &Value) -> String {
    let res = create(app, token, body).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["id"].as_str().expect("id").to_owned()
}

async fn get(app: &TestApp, token: &str, id: &str) -> TestResponse {
    app.get(&format!("{IDEAS}/{id}")).bearer(token).send().await
}

async fn patch(app: &TestApp, token: &str, id: &str, body: &Value) -> TestResponse {
    app.patch(&format!("{IDEAS}/{id}"))
        .bearer(token)
        .json(body)
        .send()
        .await
}

async fn set_hidden(app: &TestApp, token: &str, id: &str, hidden: bool) -> TestResponse {
    let action = if hidden { "hide" } else { "unhide" };
    app.post(&format!("{IDEAS}/{id}/{action}"))
        .bearer(token)
        .send()
        .await
}

async fn list(app: &TestApp, token: &str, query: &str) -> TestResponse {
    app.get(&format!("{IDEAS}?{query}"))
        .bearer(token)
        .send()
        .await
}

fn names(res: &TestResponse) -> Vec<String> {
    res.body["items"]
        .as_array()
        .unwrap_or_else(|| panic!("no items: {}", res.text))
        .iter()
        .map(|item| item["name"].as_str().expect("name").to_owned())
        .collect()
}

fn assert_field(res: &TestResponse, field: &str, code: &str) {
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.text);
    assert_eq!(
        res.body["error"]["code"], "validation_error",
        "{}",
        res.text
    );
    let codes = res.body["error"]["fields"][field]
        .as_array()
        .unwrap_or_else(|| panic!("no `{field}` errors: {}", res.text));
    assert!(
        codes.iter().any(|c| c == code),
        "`{field}` lacks `{code}`: {}",
        res.text
    );
}

async fn count_ideas(pool: &PgPool) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM gift_ideas")
        .fetch_one(pool)
        .await
        .expect("count gift ideas")
}

async fn call(
    app: &TestApp,
    method: &str,
    path: &str,
    body: &Option<Value>,
    token: Option<&str>,
) -> TestResponse {
    let mut req = match method {
        "GET" => app.get(path),
        "POST" => app.post(path),
        "PATCH" => app.patch(path),
        other => panic!("unexpected method {other}"),
    };
    if let Some(token) = token {
        req = req.bearer(token);
    }
    if let Some(body) = body {
        req = req.json(body);
    }
    req.send().await
}

#[sqlx::test]
async fn non_admin_gets_403_and_anonymous_401_on_every_gift_admin_route(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let plain = user(&app, "plain@example.com").await;
    let boss = admin(&app, &pool, "boss@example.com").await;
    let id = create_ok(&app, &boss.token, &idea_body("Hộp nến gốc")).await;

    let routes: Vec<(&str, String, Option<Value>)> = vec![
        ("GET", IDEAS.to_owned(), None),
        ("POST", IDEAS.to_owned(), Some(idea_body("Hộp nến mới"))),
        ("GET", format!("{IDEAS}/{id}"), None),
        (
            "PATCH",
            format!("{IDEAS}/{id}"),
            Some(idea_body("Hộp nến sửa")),
        ),
        ("POST", format!("{IDEAS}/{id}/hide"), None),
        ("POST", format!("{IDEAS}/{id}/unhide"), None),
        ("GET", GIFT_TYPES.to_owned(), None),
    ];

    for (method, path, body) in &routes {
        let anonymous = call(&app, method, path, body, None).await;
        assert_eq!(
            anonymous.status,
            StatusCode::UNAUTHORIZED,
            "{method} {path}: {}",
            anonymous.text
        );
        assert_eq!(anonymous.body["error"]["code"], "unauthorized");
        assert_eq!(anonymous.headers["cache-control"], "no-store");

        let denied = call(&app, method, path, body, Some(&plain.token)).await;
        assert_eq!(
            denied.status,
            StatusCode::FORBIDDEN,
            "{method} {path}: {}",
            denied.text
        );
        assert_eq!(denied.body["error"]["code"], "forbidden");
        assert_eq!(denied.headers["cache-control"], "no-store");

        // An invalid body still answers 403 for a non-admin.
        if body.is_some() {
            let bad = Some(json!({ "name": "", "price_min_vnd": 9, "price_max_vnd": 1 }));
            let denied = call(&app, method, path, &bad, Some(&plain.token)).await;
            assert_eq!(denied.status, StatusCode::FORBIDDEN, "{method} {path}");
        }
    }

    // Nothing the non-admin sent changed the catalogue.
    assert_eq!(count_ideas(&pool).await, 1);
    let original = get(&app, &boss.token, &id).await;
    assert_eq!(original.body["name"], "Hộp nến gốc", "{}", original.text);
    assert_eq!(original.body["hidden"], false, "{}", original.text);

    for (method, path, body) in &routes {
        let allowed = call(&app, method, path, body, Some(&boss.token)).await;
        assert!(
            allowed.status.is_success(),
            "{method} {path}: {}",
            allowed.text
        );
        assert_eq!(allowed.headers["cache-control"], "no-store");
    }
}

#[sqlx::test]
async fn admin_creates_reads_updates_and_lists_gift_ideas(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;

    let created = create(
        &app,
        &boss.token,
        &json!({
            "name": "  Hộp nến   thơm handmade ",
            "gift_type": " Nến thơm ",
            "price_min_vnd": 200000,
            "price_max_vnd": 400000,
            "tags": ["Thư giãn", "thư   giãn", "Handmade"],
            "occasions": ["valentine", "birthday", "valentine"]
        }),
    )
    .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    assert_eq!(created.headers["cache-control"], "no-store");
    let id = created.body["id"].as_str().expect("id").to_owned();
    assert!(id.parse::<Uuid>().is_ok(), "{id}");
    let expected = json!({
        "id": id,
        "name": "Hộp nến thơm handmade",
        "gift_type": "Nến thơm",
        "price_min_vnd": 200000,
        "price_max_vnd": 400000,
        "tags": ["thư giãn", "handmade"],
        "occasions": ["valentine", "birthday"],
        "hidden": false
    });
    assert_eq!(created.body, expected, "{}", created.text);

    let read = get(&app, &boss.token, &id).await;
    assert_eq!(read.status, StatusCode::OK, "{}", read.text);
    assert_eq!(read.headers["cache-control"], "no-store");
    assert_eq!(read.body, expected, "{}", read.text);

    // Without a gift type, tags or occasions.
    let bare = create(
        &app,
        &boss.token,
        &json!({
            "name": "Bó hoa",
            "price_min_vnd": 0,
            "price_max_vnd": 300000,
            "tags": [],
            "occasions": []
        }),
    )
    .await;
    assert_eq!(bare.status, StatusCode::CREATED, "{}", bare.text);
    assert_eq!(bare.body["gift_type"], Value::Null, "{}", bare.text);
    assert_eq!(bare.body["tags"], json!([]));
    assert_eq!(bare.body["occasions"], json!([]));
    let bare_id = bare.body["id"].as_str().expect("id").to_owned();

    // PATCH replaces every field and keeps the hidden state.
    let res = set_hidden(&app, &boss.token, &id, true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let updated = patch(
        &app,
        &boss.token,
        &id,
        &json!({
            "name": "Nến sáp ong",
            "price_min_vnd": 150000,
            "price_max_vnd": 250000,
            "tags": ["mùi hương"],
            "occasions": ["christmas"]
        }),
    )
    .await;
    assert_eq!(updated.status, StatusCode::OK, "{}", updated.text);
    assert_eq!(updated.headers["cache-control"], "no-store");
    let expected = json!({
        "id": id,
        "name": "Nến sáp ong",
        "gift_type": null,
        "price_min_vnd": 150000,
        "price_max_vnd": 250000,
        "tags": ["mùi hương"],
        "occasions": ["christmas"],
        "hidden": true
    });
    assert_eq!(updated.body, expected, "{}", updated.text);
    let read = get(&app, &boss.token, &id).await;
    assert_eq!(read.body, expected, "{}", read.text);

    let bumped: bool =
        sqlx::query_scalar("SELECT updated_at > created_at FROM gift_ideas WHERE id = $1::uuid")
            .bind(&id)
            .fetch_one(&pool)
            .await
            .expect("stored idea");
    assert!(bumped, "updated_at was bumped");

    // The list carries exactly the admin fields, hidden ideas included.
    let all = list(&app, &boss.token, "").await;
    assert_eq!(all.status, StatusCode::OK, "{}", all.text);
    assert_eq!(all.headers["cache-control"], "no-store");
    assert_eq!(all.body["total"], 2);
    assert_eq!(all.body["page"], 1);
    assert_eq!(all.body["per_page"], 50);
    assert_eq!(names(&all), ["Bó hoa", "Nến sáp ong"]);
    assert_eq!(all.body["items"][0]["id"], bare_id.as_str());
    assert_eq!(all.body["items"][1], expected, "{}", all.text);
    let mut keys: Vec<&str> = all.body["items"][0]
        .as_object()
        .expect("item object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "gift_type",
            "hidden",
            "id",
            "name",
            "occasions",
            "price_max_vnd",
            "price_min_vnd",
            "tags"
        ]
    );

    // Unknown ids and ids that are not UUIDs answer 404.
    for missing in [Uuid::new_v4().to_string(), "not-a-uuid".to_owned()] {
        let res = get(&app, &boss.token, &missing).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{missing}: {}", res.text);
        assert_eq!(res.body["error"]["code"], "not_found", "{}", res.text);
    }
}

#[sqlx::test]
async fn create_validates_fields(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;

    let with = |patch: Value| {
        let mut body = idea_body("Hộp nến thử");
        for (key, value) in patch.as_object().expect("object") {
            body[key] = value.clone();
        }
        body
    };
    let eleven_tags = json!([
        "một",
        "hai",
        "ba",
        "bốn",
        "năm",
        "sáu",
        "bảy",
        "tám",
        "chín",
        "mười",
        "mười một"
    ]);

    let cases: Vec<(Value, &str, &str)> = vec![
        (
            with(json!({ "price_min_vnd": 300000, "price_max_vnd": 200000 })),
            "price_max_vnd",
            "min_above_max",
        ),
        (
            with(json!({ "price_min_vnd": -1 })),
            "price_min_vnd",
            "out_of_range",
        ),
        (
            with(json!({ "price_max_vnd": 100_000_001 })),
            "price_max_vnd",
            "out_of_range",
        ),
        (
            with(json!({ "occasions": ["birthday", "tet"] })),
            "occasions",
            "invalid_occasion",
        ),
        (
            with(json!({ "occasions": ["Valentine"] })),
            "occasions",
            "invalid_occasion",
        ),
        (
            with(json!({ "tags": eleven_tags.clone() })),
            "tags",
            "too_many_tags",
        ),
        (
            with(json!({ "tags": ["iphone 15"] })),
            "tags",
            "invalid_tag",
        ),
        (with(json!({ "name": "  " })), "name", "required"),
        (with(json!({ "name": "a".repeat(61) })), "name", "too_long"),
        (with(json!({ "name": "Nến\u{0}thơm" })), "name", "invalid"),
        (
            with(json!({ "gift_type": "Quà\nmới" })),
            "gift_type",
            "invalid",
        ),
        (
            with(json!({ "gift_type": "a".repeat(61) })),
            "gift_type",
            "too_long",
        ),
    ];
    for (body, field, code) in cases {
        let res = create(&app, &boss.token, &body).await;
        assert_field(&res, field, code);
    }

    // Every failing field is reported at once.
    let res = create(
        &app,
        &boss.token,
        &with(json!({
            "name": "a".repeat(61),
            "price_min_vnd": 300000,
            "price_max_vnd": 200000,
            "tags": eleven_tags.clone(),
            "occasions": ["tet"]
        })),
    )
    .await;
    assert_field(&res, "name", "too_long");
    assert_field(&res, "price_max_vnd", "min_above_max");
    assert_field(&res, "tags", "too_many_tags");
    assert_field(&res, "occasions", "invalid_occasion");

    // A missing name answers 422, not 400.
    let res = create(&app, &boss.token, &json!({})).await;
    assert_field(&res, "name", "required");

    // Wrong types and unknown fields are malformed JSON.
    for body in [
        with(json!({ "price_min_vnd": "200000" })),
        with(json!({ "tags": "thư giãn" })),
        with(json!({ "hidden": true })),
    ] {
        let res = create(&app, &boss.token, &body).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.text);
        assert_eq!(res.body["error"]["code"], "invalid_json", "{}", res.text);
    }

    assert_eq!(count_ideas(&pool).await, 0, "nothing was stored");

    // The boundaries themselves are accepted.
    let edge = with(json!({
        "name": "a".repeat(60),
        "gift_type": "b".repeat(60),
        "price_min_vnd": 0,
        "price_max_vnd": 100_000_000,
        "tags": ["một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín", "mười"],
        "occasions": [
            "valentine", "white_valentine", "womens_day", "vn_womens_day", "mens_day",
            "christmas", "qixi", "birthday", "anniversary"
        ]
    }));
    let res = create(&app, &boss.token, &edge).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    assert_eq!(res.body["price_max_vnd"], 100_000_000);
    assert_eq!(res.body["tags"].as_array().map(Vec::len), Some(10));
    assert_eq!(res.body["occasions"].as_array().map(Vec::len), Some(9));
    // Equal prices are a valid range.
    let res = create(
        &app,
        &boss.token,
        &with(json!({ "price_min_vnd": 250000, "price_max_vnd": 250000 })),
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);

    // PATCH validates the same way and an invalid replacement changes nothing.
    let id = res.body["id"].as_str().expect("id").to_owned();
    let before = get(&app, &boss.token, &id).await;
    for (body, field, code) in [
        (
            with(json!({ "price_min_vnd": 300000, "price_max_vnd": 200000 })),
            "price_max_vnd",
            "min_above_max",
        ),
        (
            with(json!({ "occasions": ["tet"] })),
            "occasions",
            "invalid_occasion",
        ),
        (
            with(json!({ "tags": eleven_tags.clone() })),
            "tags",
            "too_many_tags",
        ),
        (with(json!({ "name": "a".repeat(61) })), "name", "too_long"),
    ] {
        let res = patch(&app, &boss.token, &id, &body).await;
        assert_field(&res, field, code);
    }
    let after = get(&app, &boss.token, &id).await;
    assert_eq!(after.body, before.body, "{}", after.text);

    // Unknown ids answer 404; a valid body is still required first.
    for missing in [Uuid::new_v4().to_string(), "not-a-uuid".to_owned()] {
        let res = patch(&app, &boss.token, &missing, &idea_body("Không có")).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{missing}: {}", res.text);
        assert_eq!(res.headers["cache-control"], "no-store");
        let res = patch(&app, &boss.token, &missing, &json!({})).await;
        assert_eq!(
            res.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{missing}: {}",
            res.text
        );
    }
    assert_eq!(count_ideas(&pool).await, 2);
}

#[sqlx::test]
async fn hide_and_unhide_are_idempotent(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;
    let id = create_ok(&app, &boss.token, &idea_body("Hộp nến ẩn")).await;

    let stored = || async {
        sqlx::query_as::<_, (Option<chrono::DateTime<chrono::Utc>>, bool, chrono::DateTime<chrono::Utc>)>(
            "SELECT hidden_at, updated_at > created_at, updated_at FROM gift_ideas WHERE id = $1::uuid",
        )
        .bind(&id)
        .fetch_one(&pool)
        .await
        .expect("stored idea")
    };

    let first = set_hidden(&app, &boss.token, &id, true).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.text);
    assert_eq!(first.headers["cache-control"], "no-store");
    assert_eq!(first.body["hidden"], true);
    assert_eq!(first.body["name"], "Hộp nến ẩn");
    let (hidden_at, bumped, updated) = stored().await;
    let when = hidden_at.expect("hidden_at is set");
    assert!(bumped, "hiding bumps updated_at");

    // Hiding again answers 200, keeps the first hiding time and does not
    // touch updated_at.
    let again = set_hidden(&app, &boss.token, &id, true).await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.text);
    assert_eq!(again.body, first.body);
    assert_eq!(stored().await.0, Some(when));
    assert_eq!(stored().await.2, updated, "a repeat hide keeps updated_at");

    let shown = set_hidden(&app, &boss.token, &id, false).await;
    assert_eq!(shown.status, StatusCode::OK, "{}", shown.text);
    assert_eq!(shown.body["hidden"], false);
    let (hidden_at, _, updated) = stored().await;
    assert_eq!(hidden_at, None);
    let again = set_hidden(&app, &boss.token, &id, false).await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.text);
    assert_eq!(again.body, shown.body);
    assert_eq!(
        stored().await.2,
        updated,
        "a repeat unhide keeps updated_at"
    );

    for missing in [Uuid::new_v4().to_string(), "not-a-uuid".to_owned()] {
        for hidden in [true, false] {
            let res = set_hidden(&app, &boss.token, &missing, hidden).await;
            assert_eq!(res.status, StatusCode::NOT_FOUND, "{missing}: {}", res.text);
            assert_eq!(res.headers["cache-control"], "no-store");
        }
    }
}

#[sqlx::test]
async fn list_filters_hidden_searches_without_accents_and_paginates(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;
    for name in ["An Nến Thơm", "Bánh Kem Dâu", "Chè Hạt Sen"] {
        create_ok(&app, &boss.token, &idea_body(name)).await;
    }
    let hidden_id = create_ok(&app, &boss.token, &idea_body("Đồng Hồ Gỗ")).await;
    let res = set_hidden(&app, &boss.token, &hidden_id, true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);

    let all = list(&app, &boss.token, "").await;
    assert_eq!(all.status, StatusCode::OK, "{}", all.text);
    assert_eq!(all.body["total"], 4);
    assert_eq!(all.body["page"], 1);
    assert_eq!(all.body["per_page"], 50);
    assert_eq!(
        names(&all),
        ["An Nến Thơm", "Bánh Kem Dâu", "Chè Hạt Sen", "Đồng Hồ Gỗ"]
    );

    let hidden = list(&app, &boss.token, "hidden=true").await;
    assert_eq!(names(&hidden), ["Đồng Hồ Gỗ"]);
    assert_eq!(hidden.body["total"], 1);
    assert_eq!(hidden.body["items"][0]["hidden"], true);
    let visible = list(&app, &boss.token, "hidden=false").await;
    assert_eq!(
        names(&visible),
        ["An Nến Thơm", "Bánh Kem Dâu", "Chè Hạt Sen"]
    );
    assert_eq!(visible.body["total"], 3);

    let page2 = list(&app, &boss.token, "per_page=3&page=2").await;
    assert_eq!(page2.status, StatusCode::OK, "{}", page2.text);
    assert_eq!(names(&page2), ["Đồng Hồ Gỗ"]);
    assert_eq!(page2.body["total"], 4);
    assert_eq!(page2.body["page"], 2);
    assert_eq!(page2.body["per_page"], 3);
    let beyond = list(&app, &boss.token, "per_page=3&page=3").await;
    assert_eq!(beyond.status, StatusCode::OK, "{}", beyond.text);
    assert_eq!(names(&beyond), Vec::<String>::new());
    assert_eq!(beyond.body["total"], 4);

    // The search ignores accents, case and extra spaces, and finds hidden
    // ideas too.
    let found = list(&app, &boss.token, "q=dong%20ho").await;
    assert_eq!(names(&found), ["Đồng Hồ Gỗ"]);
    let found = list(&app, &boss.token, "q=%20%20NEN%20%20THOM%20").await;
    assert_eq!(names(&found), ["An Nến Thơm"]);
    let found = list(&app, &boss.token, "q=b%C3%A1nh%20kem").await;
    assert_eq!(names(&found), ["Bánh Kem Dâu"]);
    let found = list(&app, &boss.token, "q=s&hidden=false").await;
    assert_eq!(names(&found), ["Chè Hạt Sen"]);
    assert_eq!(found.body["total"], 1);
    let found = list(&app, &boss.token, "q=go&hidden=false").await;
    assert_eq!(names(&found), Vec::<String>::new());
    assert_eq!(found.body["total"], 0);
    // Punctuation such as `%` and `_` is a separator in the search key, so no
    // wildcard reaches LIKE (escaping itself is tested in `shared::sql`).
    let found = list(&app, &boss.token, "q=a%25n").await;
    assert_eq!(found.status, StatusCode::OK, "{}", found.text);
    assert_eq!(names(&found), Vec::<String>::new());

    let bad = list(&app, &boss.token, "hidden=maybe").await;
    assert_field(&bad, "hidden", "invalid_choice");
    let bad = list(&app, &boss.token, "per_page=101&page=abc").await;
    assert_field(&bad, "per_page", "out_of_range");
    assert_field(&bad, "page", "invalid");
    let bad = list(&app, &boss.token, &format!("q={}", "a".repeat(61))).await;
    assert_field(&bad, "q", "too_long");
    let bad = list(&app, &boss.token, "q=%25").await;
    assert_field(&bad, "q", "invalid");
    let bad = list(&app, &boss.token, "page=1&page=2").await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{}", bad.text);
    assert_eq!(bad.body["error"]["code"], "invalid_query");
}

/// The distinct gift names of the dictionary, read from the database.
async fn dictionary_gift_names(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar::<_, String>(
        "SELECT DISTINCT gift_name FROM keywords WHERE kind = 'gift' ORDER BY gift_name",
    )
    .fetch_all(pool)
    .await
    .expect("gift names")
}

fn items(res: &TestResponse) -> Vec<String> {
    res.body["items"]
        .as_array()
        .unwrap_or_else(|| panic!("no items: {}", res.text))
        .iter()
        .map(|item| item.as_str().expect("a gift type is a string").to_owned())
        .collect()
}

#[sqlx::test]
async fn gift_types_lists_distinct_dictionary_gift_names(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;

    // The seeded dictionary has both "son" and "son môi" as gift "Son".
    let res = app.get(GIFT_TYPES).bearer(&boss.token).send().await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.headers["cache-control"], "no-store");
    let types = items(&res);
    assert_eq!(types, dictionary_gift_names(&pool).await);
    assert_eq!(types.iter().filter(|t| *t == "Son").count(), 1, "{types:?}");
    assert!(types.iter().any(|t| t == "Bánh kem"), "{types:?}");
    // Only gift names: no phrase of another kind.
    for phrase in ["son môi", "mua", "thư giãn", "không"] {
        assert!(!types.iter().any(|t| t == phrase), "{phrase}: {types:?}");
    }
    // Only `items`: no keyword ids, phrases or tags.
    assert_eq!(
        res.body
            .as_object()
            .map(|o| o.keys().cloned().collect::<Vec<_>>()),
        Some(vec!["items".to_owned()]),
        "{}",
        res.text
    );

    // A new phrase for an existing gift adds nothing; a new gift name is
    // listed once.
    for body in [
        json!({ "kind": "gift", "phrase": "son dưỡng", "gift_name": "Son" }),
        json!({ "kind": "gift", "phrase": "zzq bánh quy", "gift_name": "Bánh quy zzq" }),
        json!({ "kind": "gift", "phrase": "zzq bánh quy bơ", "gift_name": "Bánh quy zzq" }),
    ] {
        let res = app
            .post(KEYWORDS)
            .bearer(&boss.token)
            .json(&body)
            .send()
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    }
    let res = app.get(GIFT_TYPES).bearer(&boss.token).send().await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let after = items(&res);
    assert_eq!(after, dictionary_gift_names(&pool).await);
    assert_eq!(after.len(), types.len() + 1, "{after:?}");
    assert_eq!(after.iter().filter(|t| *t == "Son").count(), 1, "{after:?}");
    assert_eq!(
        after.iter().filter(|t| *t == "Bánh quy zzq").count(),
        1,
        "{after:?}"
    );
}

/// `visible()` feeds gift selection (Task 4 onward): hidden ideas are left
/// out, and a row changed outside the API that breaks the gift idea rules is
/// skipped instead of failing the whole list (same rule as places).
#[sqlx::test]
async fn visible_skips_hidden_and_broken_rows(pool: PgPool) {
    use datenaow::modules::gifts::domain::GiftIdeaRepository;
    use datenaow::modules::gifts::infrastructure::PgGiftIdeaRepository;

    let app = TestApp::new(pool.clone());
    let admin = admin(&app, &pool, "gift-visible-admin@example.com").await;
    let shown = create_ok(&app, &admin.token, &idea_body("Nến thơm gỗ")).await;
    let hidden = create_ok(&app, &admin.token, &idea_body("Nến thơm hoa")).await;
    assert_eq!(
        set_hidden(&app, &admin.token, &hidden, true).await.status,
        StatusCode::OK
    );
    // A tag with digits passes the table's CHECKs but not the domain rules.
    sqlx::query(
        "INSERT INTO gift_ideas (name, price_min_vnd, price_max_vnd, tags, search_text)
         VALUES ('Hỏng', 0, 1000, ARRAY['quà 2'], 'hong')",
    )
    .execute(&pool)
    .await
    .expect("broken row inserted");

    let ideas = PgGiftIdeaRepository::new(pool.clone())
        .visible()
        .await
        .expect("visible() does not fail on a broken row");
    let ids: Vec<String> = ideas.iter().map(|idea| idea.id.to_string()).collect();
    assert_eq!(ids, vec![shown]);
    assert!(ideas.iter().all(|idea| !idea.hidden));
}
