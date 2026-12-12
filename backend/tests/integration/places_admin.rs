//! Admin API of the place catalogue (plan 3 Task 2, P39, P43, P44). Every
//! admin request re-reads the role from the database (P7) and every admin
//! use case checks it again (P29).

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::users::domain::{Email, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use datenaow::shared::actor::Role;

use crate::common::{TestApp, TestResponse};

const PASSWORD: &str = "correct horse battery";
const PLACES: &str = "/api/v1/admin/places";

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

/// A valid place body; open Saturday 18:00 until Sunday 02:00.
fn place_body(name: &str) -> Value {
    json!({
        "name": name,
        "address": "12 Lê Lợi, Bến Nghé",
        "district": "Quận 1",
        "lat": 10.7725,
        "lng": 106.698,
        "price_min_vnd": 50000,
        "price_max_vnd": 120000,
        "rating": 4.3,
        "category": "cafe",
        "tags": ["Lãng mạn", "yên tĩnh"],
        "opening_hours": [{ "weekday": 5, "opens_at": "18:00", "closes_at": "02:00" }]
    })
}

async fn create(app: &TestApp, token: &str, body: &Value) -> TestResponse {
    app.post(PLACES).bearer(token).json(body).send().await
}

/// Creates a place and returns its id.
async fn create_ok(app: &TestApp, token: &str, body: &Value) -> String {
    let res = create(app, token, body).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["id"].as_str().expect("id").to_owned()
}

async fn get(app: &TestApp, token: &str, id: &str) -> TestResponse {
    app.get(&format!("{PLACES}/{id}"))
        .bearer(token)
        .send()
        .await
}

async fn set_hidden(app: &TestApp, token: &str, id: &str, hidden: bool) -> TestResponse {
    let action = if hidden { "hide" } else { "unhide" };
    app.post(&format!("{PLACES}/{id}/{action}"))
        .bearer(token)
        .send()
        .await
}

async fn list(app: &TestApp, token: &str, query: &str) -> TestResponse {
    app.get(&format!("{PLACES}?{query}"))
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

async fn count_places(pool: &PgPool) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM places")
        .fetch_one(pool)
        .await
        .expect("count places")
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
async fn non_admin_gets_403_and_anonymous_401_on_every_admin_place_route(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let plain = user(&app, "plain@example.com").await;
    let boss = admin(&app, &pool, "boss@example.com").await;
    let id = create_ok(&app, &boss.token, &place_body("Quán Gốc")).await;

    let routes: Vec<(&str, String, Option<Value>)> = vec![
        ("GET", PLACES.to_owned(), None),
        ("POST", PLACES.to_owned(), Some(place_body("Quán Mới"))),
        ("GET", format!("{PLACES}/{id}"), None),
        (
            "PATCH",
            format!("{PLACES}/{id}"),
            Some(place_body("Quán Sửa")),
        ),
        ("POST", format!("{PLACES}/{id}/hide"), None),
        ("POST", format!("{PLACES}/{id}/unhide"), None),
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
            let bad = Some(json!({ "name": "" }));
            let denied = call(&app, method, path, &bad, Some(&plain.token)).await;
            assert_eq!(denied.status, StatusCode::FORBIDDEN, "{method} {path}");
        }
    }

    // Nothing the non-admin sent changed the catalogue.
    assert_eq!(count_places(&pool).await, 1);
    let original = get(&app, &boss.token, &id).await;
    assert_eq!(original.body["name"], "Quán Gốc", "{}", original.text);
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
async fn admin_creates_place_with_overnight_hours_and_reads_it_back(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;

    let mut body = place_body("  Cà phê   Mây ");
    body["opening_hours"] = json!([
        { "weekday": 6, "opens_at": "07:00", "closes_at": "11:30" },
        { "weekday": 5, "opens_at": "18:00", "closes_at": "02:00" },
        { "weekday": 6, "opens_at": "13:00", "closes_at": "22:00" }
    ]);
    let created = create(&app, &boss.token, &body).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    assert_eq!(created.headers["cache-control"], "no-store");

    let id = created.body["id"].as_str().expect("id");
    assert!(id.parse::<Uuid>().is_ok(), "{id}");
    let expected = json!({
        "id": id,
        "name": "Cà phê Mây",
        "address": "12 Lê Lợi, Bến Nghé",
        "district": "Quận 1",
        "lat": 10.7725,
        "lng": 106.698,
        "price_min_vnd": 50000,
        "price_max_vnd": 120000,
        "rating": 4.3,
        "category": "cafe",
        "tags": ["lãng mạn", "yên tĩnh"],
        "photo_url": null,
        "hidden": false,
        "opening_hours": [
            { "weekday": 5, "opens_at": "18:00", "closes_at": "02:00" },
            { "weekday": 6, "opens_at": "07:00", "closes_at": "11:30" },
            { "weekday": 6, "opens_at": "13:00", "closes_at": "22:00" }
        ]
    });
    assert_eq!(created.body, expected, "{}", created.text);

    let read = get(&app, &boss.token, id).await;
    assert_eq!(read.status, StatusCode::OK, "{}", read.text);
    assert_eq!(read.body, expected, "{}", read.text);

    // Stored ×10 (P39) and searchable without accents.
    let (rating_x10, search_text): (i16, String) =
        sqlx::query_as("SELECT rating_x10, search_text FROM places WHERE id = $1::uuid")
            .bind(id)
            .fetch_one(&pool)
            .await
            .expect("stored place");
    assert_eq!(rating_x10, 43);
    assert_eq!(search_text, "ca phe may 12 le loi ben nghe quan 1");

    // A place without hours has unknown hours.
    let mut no_hours = place_body("Không giờ");
    no_hours
        .as_object_mut()
        .expect("object")
        .remove("opening_hours");
    let res = create(&app, &boss.token, &no_hours).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    assert_eq!(res.body["opening_hours"], json!([]));

    // Unknown ids and ids that are not UUIDs answer 404.
    for missing in [Uuid::new_v4().to_string(), "not-a-uuid".to_owned()] {
        let res = get(&app, &boss.token, &missing).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{missing}: {}", res.text);
    }
}

#[sqlx::test]
async fn create_validates_fields(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;

    let with = |patch: Value| {
        let mut body = place_body("Quán Thử");
        for (key, value) in patch.as_object().expect("object") {
            body[key] = value.clone();
        }
        body
    };

    let cases: Vec<(Value, &str, &str)> = vec![
        (
            with(json!({ "price_min_vnd": 300000, "price_max_vnd": 200000 })),
            "price_min_vnd",
            "min_above_max",
        ),
        (
            with(json!({ "price_max_vnd": 100_000_001 })),
            "price_max_vnd",
            "out_of_range",
        ),
        (with(json!({ "lat": 21.0285 })), "lat", "out_of_range"),
        (with(json!({ "lng": 105.8 })), "lng", "out_of_range"),
        (
            with(
                json!({ "tags": ["một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín", "mười", "mười một"] }),
            ),
            "tags",
            "too_many_tags",
        ),
        (
            with(json!({ "tags": ["iphone 15"] })),
            "tags",
            "invalid_tag",
        ),
        (
            with(json!({ "opening_hours": [
                { "weekday": 0, "opens_at": "08:00", "closes_at": "12:00" },
                { "weekday": 0, "opens_at": "11:00", "closes_at": "14:00" }
            ] })),
            "opening_hours",
            "overlapping_hours",
        ),
        (
            with(json!({ "opening_hours": [
                { "weekday": 6, "opens_at": "20:00", "closes_at": "03:00" },
                { "weekday": 0, "opens_at": "02:00", "closes_at": "10:00" }
            ] })),
            "opening_hours",
            "overlapping_hours",
        ),
        (
            with(
                json!({ "opening_hours": [{ "weekday": 0, "opens_at": "09:00", "closes_at": "09:00" }] }),
            ),
            "opening_hours",
            "invalid_hours",
        ),
        (
            with(
                json!({ "opening_hours": [{ "weekday": 7, "opens_at": "09:00", "closes_at": "10:00" }] }),
            ),
            "opening_hours",
            "invalid_hours",
        ),
        (
            with(
                json!({ "opening_hours": [{ "weekday": 1, "opens_at": "09:00:00", "closes_at": "10:00" }] }),
            ),
            "opening_hours",
            "invalid_hours",
        ),
        (
            with(
                json!({ "opening_hours": [{ "weekday": 1, "opens_at": "9:00", "closes_at": "24:00" }] }),
            ),
            "opening_hours",
            "invalid_hours",
        ),
        (with(json!({ "rating": 5.1 })), "rating", "out_of_range"),
        (with(json!({ "rating": 0.9 })), "rating", "out_of_range"),
        // Not on a 0.1 step: 4.25 would need rating_x10 = 42.5.
        (with(json!({ "rating": 4.25 })), "rating", "out_of_range"),
        (
            with(json!({ "category": "shop" })),
            "category",
            "invalid_choice",
        ),
        (with(json!({ "category": "" })), "category", "required"),
        (with(json!({ "name": "  " })), "name", "required"),
        (with(json!({ "name": "a".repeat(101) })), "name", "too_long"),
        (
            with(json!({ "address": "a".repeat(201) })),
            "address",
            "too_long",
        ),
        (with(json!({ "district": "" })), "district", "required"),
        (
            with(json!({ "district": "a".repeat(51) })),
            "district",
            "too_long",
        ),
    ];
    for (body, field, code) in cases {
        let res = create(&app, &boss.token, &body).await;
        assert_field(&res, field, code);
    }

    // Missing fields answer 422 with each field name, not 400.
    let res = create(&app, &boss.token, &json!({})).await;
    for field in [
        "name",
        "address",
        "district",
        "lat",
        "lng",
        "price_min_vnd",
        "price_max_vnd",
        "rating",
        "category",
    ] {
        assert_field(&res, field, "required");
    }

    // Wrong types and unknown fields are malformed JSON.
    for body in [
        with(json!({ "lat": "10.7" })),
        with(json!({ "area": "Quận 1" })),
    ] {
        let res = create(&app, &boss.token, &body).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.text);
        assert_eq!(res.body["error"]["code"], "invalid_json", "{}", res.text);
    }

    assert_eq!(count_places(&pool).await, 0, "nothing was stored");

    // The boundaries themselves are accepted.
    let edge = with(json!({
        "rating": 1.0,
        "price_min_vnd": 0,
        "price_max_vnd": 100_000_000,
        "lat": 11.2,
        "lng": 106.3,
        "opening_hours": [{ "weekday": 6, "opens_at": "00:00", "closes_at": "23:59" }]
    }));
    let res = create(&app, &boss.token, &edge).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    assert_eq!(res.body["rating"], 1.0);
}

#[sqlx::test]
async fn update_replaces_opening_hours_atomically(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;

    let mut body = place_body("Phở Cũ");
    body["opening_hours"] = json!([
        { "weekday": 0, "opens_at": "06:00", "closes_at": "10:00" },
        { "weekday": 0, "opens_at": "16:00", "closes_at": "21:00" },
        { "weekday": 2, "opens_at": "06:00", "closes_at": "21:00" }
    ]);
    let id = create_ok(&app, &boss.token, &body).await;

    let mut new_body = place_body("Bún Mới");
    new_body["category"] = json!("food");
    new_body["rating"] = json!(4.8);
    new_body["district"] = json!("Bình Thạnh");
    new_body["opening_hours"] =
        json!([{ "weekday": 4, "opens_at": "17:00", "closes_at": "23:00" }]);
    let res = app
        .patch(&format!("{PLACES}/{id}"))
        .bearer(&boss.token)
        .json(&new_body)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.headers["cache-control"], "no-store");
    assert_eq!(res.body["id"], id.as_str());
    assert_eq!(res.body["name"], "Bún Mới");
    assert_eq!(res.body["category"], "food");
    assert_eq!(res.body["rating"], 4.8);
    assert_eq!(res.body["district"], "Bình Thạnh");
    let only_new = json!([{ "weekday": 4, "opens_at": "17:00", "closes_at": "23:00" }]);
    assert_eq!(res.body["opening_hours"], only_new, "{}", res.text);

    let read = get(&app, &boss.token, &id).await;
    assert_eq!(read.body, res.body, "{}", read.text);
    let rows = sqlx::query_scalar::<_, i64>(
        "SELECT count(*) FROM place_opening_hours WHERE place_id = $1::uuid",
    )
    .bind(&id)
    .fetch_one(&pool)
    .await
    .expect("count hours");
    assert_eq!(rows, 1, "the old ranges are gone");

    // `updated_at` moves and the search text follows the new name.
    let (bumped, search_text): (bool, String) = sqlx::query_as(
        "SELECT updated_at > created_at, search_text FROM places WHERE id = $1::uuid",
    )
    .bind(&id)
    .fetch_one(&pool)
    .await
    .expect("stored place");
    assert!(bumped, "updated_at was bumped");
    assert!(search_text.starts_with("bun moi "), "{search_text}");

    // An invalid replacement changes nothing, hours included.
    let mut invalid = place_body("Không Được");
    invalid["opening_hours"] = json!([
        { "weekday": 1, "opens_at": "08:00", "closes_at": "12:00" },
        { "weekday": 1, "opens_at": "10:00", "closes_at": "13:00" }
    ]);
    let rejected = app
        .patch(&format!("{PLACES}/{id}"))
        .bearer(&boss.token)
        .json(&invalid)
        .send()
        .await;
    assert_field(&rejected, "opening_hours", "overlapping_hours");
    let unchanged = get(&app, &boss.token, &id).await;
    assert_eq!(unchanged.body, res.body, "{}", unchanged.text);

    // An empty list clears the hours (unknown hours).
    let mut cleared = new_body.clone();
    cleared["opening_hours"] = json!([]);
    let res = app
        .patch(&format!("{PLACES}/{id}"))
        .bearer(&boss.token)
        .json(&cleared)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["opening_hours"], json!([]));

    // Unknown ids answer 404; a valid body is still required first.
    for missing in [Uuid::new_v4().to_string(), "not-a-uuid".to_owned()] {
        let res = app
            .patch(&format!("{PLACES}/{missing}"))
            .bearer(&boss.token)
            .json(&new_body)
            .send()
            .await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{missing}: {}", res.text);
        let res = app
            .patch(&format!("{PLACES}/{missing}"))
            .bearer(&boss.token)
            .json(&json!({}))
            .send()
            .await;
        assert_eq!(
            res.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{missing}: {}",
            res.text
        );
    }
    assert_eq!(count_places(&pool).await, 1);
}

#[sqlx::test]
async fn hide_and_unhide_are_idempotent(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;
    let id = create_ok(&app, &boss.token, &place_body("Quán Ẩn")).await;

    let hidden_at = || async {
        sqlx::query_scalar::<_, Option<chrono::DateTime<chrono::Utc>>>(
            "SELECT hidden_at FROM places WHERE id = $1::uuid",
        )
        .bind(&id)
        .fetch_one(&pool)
        .await
        .expect("hidden_at")
    };

    let first = set_hidden(&app, &boss.token, &id, true).await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.text);
    assert_eq!(first.body["hidden"], true);
    assert_eq!(first.body["name"], "Quán Ẩn");
    let when = hidden_at().await.expect("hidden_at is set");

    // Hiding again answers 200 and keeps the first hiding time.
    let again = set_hidden(&app, &boss.token, &id, true).await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.text);
    assert_eq!(again.body, first.body);
    assert_eq!(hidden_at().await, Some(when));

    let shown = set_hidden(&app, &boss.token, &id, false).await;
    assert_eq!(shown.status, StatusCode::OK, "{}", shown.text);
    assert_eq!(shown.body["hidden"], false);
    assert_eq!(hidden_at().await, None);
    let again = set_hidden(&app, &boss.token, &id, false).await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.text);
    assert_eq!(again.body, shown.body);

    for missing in [Uuid::new_v4().to_string(), "not-a-uuid".to_owned()] {
        for hidden in [true, false] {
            let res = set_hidden(&app, &boss.token, &missing, hidden).await;
            assert_eq!(res.status, StatusCode::NOT_FOUND, "{missing}: {}", res.text);
            assert_eq!(res.headers["cache-control"], "no-store");
        }
    }
}

#[sqlx::test]
async fn admin_list_filters_hidden_and_paginates(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;
    for name in ["An Cafe", "Bánh Mì Bình", "Chè Cô Ba"] {
        create_ok(&app, &boss.token, &place_body(name)).await;
    }
    let hidden_id = create_ok(&app, &boss.token, &place_body("Đã Đóng")).await;
    let res = set_hidden(&app, &boss.token, &hidden_id, true).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);

    let all = list(&app, &boss.token, "").await;
    assert_eq!(all.status, StatusCode::OK, "{}", all.text);
    assert_eq!(all.body["total"], 4);
    assert_eq!(all.body["page"], 1);
    assert_eq!(all.body["per_page"], 50);
    assert_eq!(
        names(&all),
        ["An Cafe", "Bánh Mì Bình", "Chè Cô Ba", "Đã Đóng"]
    );
    // The admin list carries coordinates, hours and the hidden flag.
    let first = &all.body["items"][0];
    for key in ["lat", "lng", "hidden", "opening_hours", "photo_url"] {
        assert!(first.get(key).is_some(), "missing {key}: {first}");
    }

    let hidden = list(&app, &boss.token, "hidden=true").await;
    assert_eq!(names(&hidden), ["Đã Đóng"]);
    assert_eq!(hidden.body["total"], 1);
    assert_eq!(hidden.body["items"][0]["hidden"], true);
    let visible = list(&app, &boss.token, "hidden=false").await;
    assert_eq!(names(&visible), ["An Cafe", "Bánh Mì Bình", "Chè Cô Ba"]);
    assert_eq!(visible.body["total"], 3);

    let page2 = list(&app, &boss.token, "per_page=3&page=2").await;
    assert_eq!(page2.status, StatusCode::OK, "{}", page2.text);
    assert_eq!(names(&page2), ["Đã Đóng"]);
    assert_eq!(page2.body["total"], 4);
    assert_eq!(page2.body["per_page"], 3);

    // The admin search also finds hidden places, without accents.
    let found = list(&app, &boss.token, "q=da%20dong").await;
    assert_eq!(names(&found), ["Đã Đóng"]);
    let found = list(&app, &boss.token, "q=binh&hidden=false").await;
    assert_eq!(names(&found), ["Bánh Mì Bình"]);

    let bad = list(&app, &boss.token, "hidden=maybe").await;
    assert_field(&bad, "hidden", "invalid_choice");
    let bad = list(&app, &boss.token, "per_page=101&page=abc").await;
    assert_field(&bad, "per_page", "out_of_range");
    assert_field(&bad, "page", "invalid");
    let bad = list(&app, &boss.token, &format!("q={}", "a".repeat(61))).await;
    assert_field(&bad, "q", "too_long");
    let bad = list(&app, &boss.token, "page=1&page=2").await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{}", bad.text);
    assert_eq!(bad.body["error"]["code"], "invalid_query");
}
