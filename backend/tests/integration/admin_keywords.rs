//! Admin API for the keyword dictionary and the unrecognised-phrase list
//! (plan 2 Task 9, P15, P29, P30). Every admin request re-reads the role from
//! the database (P7). The seeded dictionary (P20) is always present, so these
//! tests use their own phrases and `q` filters.

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::users::domain::{Email, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use datenaow::modules::wishes::application::get_wishes_for_giver::GetWishesForGiverQuery;
use datenaow::shared::actor::Role;

use crate::common::{TestApp, TestResponse};

const PASSWORD: &str = "correct horse battery";
const KEYWORDS: &str = "/api/v1/admin/keywords";
const UNRECOGNIZED: &str = "/api/v1/admin/unrecognized-keywords";

/// A signed-in user: access token and id.
struct User {
    token: String,
    id: Uuid,
}

async fn user(app: &TestApp, email: &str) -> User {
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

async fn set_role(pool: &PgPool, email: &str, role: Role) {
    let changed = PgUserRepository::new(pool.clone())
        .set_role(&Email::parse(email).expect("valid email"), role)
        .await
        .expect("set_role runs");
    assert!(changed, "user {email} exists");
}

/// Registers `email` and makes it an admin. The token was issued with the
/// `user` role; the guard reads the role from the database, so it works.
async fn admin(app: &TestApp, pool: &PgPool, email: &str) -> User {
    let admin = user(app, email).await;
    set_role(pool, email, Role::Admin).await;
    admin
}

/// Percent-encodes a query value (everything except unreserved characters).
fn enc(value: &str) -> String {
    value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

async fn create(app: &TestApp, token: &str, body: Value) -> TestResponse {
    app.post(KEYWORDS).bearer(token).json(&body).send().await
}

async fn list(app: &TestApp, token: &str, query: &str) -> TestResponse {
    app.get(&format!("{KEYWORDS}?{query}"))
        .bearer(token)
        .send()
        .await
}

async fn unrecognized(app: &TestApp, token: &str) -> TestResponse {
    let res = app
        .get(&format!("{UNRECOGNIZED}?per_page=100"))
        .bearer(token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res
}

fn phrases(res: &TestResponse) -> Vec<String> {
    res.body["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|item| item["phrase"].as_str().expect("phrase").to_owned())
        .collect()
}

fn entry<'a>(res: &'a TestResponse, phrase: &str) -> Option<&'a Value> {
    res.body["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|item| item["phrase"] == phrase)
}

async fn add_wish(app: &TestApp, token: &str, body: &str) {
    let res = app
        .post("/api/v1/wishes")
        .bearer(token)
        .json(&json!({ "body": body }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
}

/// Three different users write `body` as a wish.
async fn three_users_write(app: &TestApp, prefix: &str, body: &str) -> Vec<User> {
    let mut users = Vec::new();
    for i in 0..3 {
        let u = user(app, &format!("{prefix}{i}@example.com")).await;
        add_wish(app, &u.token, body).await;
        users.push(u);
    }
    users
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
        .unwrap_or_else(|| panic!("no `{field}` error: {}", res.text));
    assert!(
        codes.iter().any(|c| c == code),
        "{field}/{code}: {}",
        res.text
    );
}

/// Every admin route with a body that would be valid for an admin.
fn admin_routes() -> Vec<(&'static str, String, Option<Value>)> {
    let id = Uuid::from_u128(7);
    let keyword = json!({ "kind": "stopword", "phrase": "zzq quyền" });
    vec![
        ("GET", KEYWORDS.to_owned(), None),
        ("POST", KEYWORDS.to_owned(), Some(keyword.clone())),
        ("PATCH", format!("{KEYWORDS}/{id}"), Some(keyword)),
        ("DELETE", format!("{KEYWORDS}/{id}"), None),
        ("GET", UNRECOGNIZED.to_owned(), None),
        ("DELETE", format!("{UNRECOGNIZED}/{id}"), None),
    ]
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
        "DELETE" => app.delete(path),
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
async fn non_admin_gets_403_and_anonymous_401_on_every_admin_route(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let plain = user(&app, "plain@example.com").await;
    let boss = admin(&app, &pool, "boss@example.com").await;

    for (method, path, body) in admin_routes() {
        let anonymous = call(&app, method, &path, &body, None).await;
        assert_eq!(
            anonymous.status,
            StatusCode::UNAUTHORIZED,
            "{method} {path}: {}",
            anonymous.text
        );
        assert_eq!(anonymous.body["error"]["code"], "unauthorized");
        assert_eq!(anonymous.headers["cache-control"], "no-store");

        let denied = call(&app, method, &path, &body, Some(&plain.token)).await;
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
            let bad = Some(json!({ "kind": "robot" }));
            let denied = call(&app, method, &path, &bad, Some(&plain.token)).await;
            assert_eq!(denied.status, StatusCode::FORBIDDEN, "{method} {path}");
        }

        let allowed = call(&app, method, &path, &body, Some(&boss.token)).await;
        assert!(
            ![StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN].contains(&allowed.status),
            "{method} {path}: {}",
            allowed.text
        );
        assert_eq!(allowed.headers["cache-control"], "no-store");
    }

    // The non-admin attempt created nothing.
    let res = list(&app, &boss.token, "q=zzq").await;
    assert_eq!(
        res.body["total"], 1,
        "only the admin's create: {}",
        res.text
    );
}

#[sqlx::test]
async fn demoted_admin_loses_access_immediately(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;
    assert_eq!(list(&app, &boss.token, "").await.status, StatusCode::OK);
    assert_eq!(unrecognized(&app, &boss.token).await.status, StatusCode::OK);

    set_role(&pool, "boss@example.com", Role::User).await;

    // Same, still valid token.
    let res = list(&app, &boss.token, "").await;
    assert_eq!(res.status, StatusCode::FORBIDDEN, "{}", res.text);
    let res = create(
        &app,
        &boss.token,
        json!({ "kind": "stopword", "phrase": "zzq sau" }),
    )
    .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN, "{}", res.text);
    let res = app.get(UNRECOGNIZED).bearer(&boss.token).send().await;
    assert_eq!(res.status, StatusCode::FORBIDDEN, "{}", res.text);
}

/// Review Focus 6: an edit is used by the very next analysis, without a
/// restart, also for a wish saved before the edit.
#[sqlx::test]
async fn admin_creates_keyword_and_next_analysis_uses_it(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;
    let an = user(&app, "an@example.com").await;
    // Wishes are read for gift selection only through An's linked giver.
    let binh = user(&app, "binh@example.com").await;
    app.link(&an.token, &binh.token).await;
    add_wish(&app, &an.token, "muốn nến sáp ong").await;

    let gift_names = || async {
        let analyzed = app
            .state
            .wishes
            .for_giver
            .execute(GetWishesForGiverQuery { giver_id: binh.id })
            .await
            .expect("analyse");
        // A wish without a known gift is left out of the result.
        assert!(analyzed.len() <= 1);
        analyzed
            .iter()
            .flat_map(|wish| wish.analysis.items.iter())
            .map(|item| item.gift_name.clone())
            .collect::<Vec<_>>()
    };
    // Loads and caches the dictionary.
    assert!(gift_names().await.is_empty());

    let res = create(
        &app,
        &boss.token,
        json!({
            "kind": "gift",
            "phrase": "  Nến Sáp  Ong ",
            "gift_name": "Nến sáp ong",
            "tags": ["Thư giãn", "mùi hương"]
        }),
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    assert_eq!(res.body["kind"], "gift");
    assert_eq!(res.body["phrase"], "nến sáp ong");
    assert_eq!(res.body["gift_name"], "Nến sáp ong");
    assert_eq!(res.body["tags"], json!(["thư giãn", "mùi hương"]));
    assert!(res.body["replacement"].is_null());
    let id = res.body["id"].as_str().expect("id").to_owned();

    assert_eq!(gift_names().await, ["Nến sáp ong"]);

    let res = app
        .patch(&format!("{KEYWORDS}/{id}"))
        .bearer(&boss.token)
        .json(&json!({ "kind": "gift", "phrase": "nến sáp ong", "gift_name": "Nến ong" }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["gift_name"], "Nến ong");
    assert_eq!(res.body["tags"], json!([]), "PATCH replaces every field");
    assert_eq!(gift_names().await, ["Nến ong"]);

    let res = app
        .delete(&format!("{KEYWORDS}/{id}"))
        .bearer(&boss.token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    assert!(gift_names().await.is_empty());
}

#[sqlx::test]
async fn create_validates_fields_by_kind(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;

    let cases = [
        (
            json!({ "kind": "gift", "phrase": "zzq quà" }),
            "gift_name",
            "required",
        ),
        (
            json!({ "kind": "gift", "phrase": "zzq quà", "gift_name": "Quà\nmới" }),
            "gift_name",
            "invalid",
        ),
        (
            json!({ "kind": "gift", "phrase": "zzq quà", "gift_name": "a".repeat(61) }),
            "gift_name",
            "too_long",
        ),
        (
            json!({ "kind": "context", "phrase": "zzq vui", "gift_name": "Vui" }),
            "gift_name",
            "not_allowed",
        ),
        (
            json!({ "kind": "negation", "phrase": "zzq không", "tags": ["vui"] }),
            "tags",
            "not_allowed",
        ),
        (
            json!({ "kind": "context", "phrase": "zzq vui", "tags": ["top 10"] }),
            "tags",
            "has_digits",
        ),
        (
            json!({ "kind": "alias", "phrase": "zzq iu", "replacement": "yêu" }),
            "phrase",
            "too_many_words",
        ),
        (
            json!({ "kind": "alias", "phrase": "zzqiu" }),
            "replacement",
            "required",
        ),
        (
            json!({ "kind": "stopword", "phrase": "zzq nhé", "replacement": "nha" }),
            "replacement",
            "not_allowed",
        ),
        (
            json!({ "kind": "stopword", "phrase": "zzq một hai ba bốn" }),
            "phrase",
            "too_many_words",
        ),
        (
            json!({ "kind": "stopword", "phrase": "zzq 300k" }),
            "phrase",
            "has_digits",
        ),
        (
            json!({ "kind": "stopword", "phrase": "  !! " }),
            "phrase",
            "required",
        ),
        (json!({ "kind": "stopword" }), "phrase", "required"),
        (
            json!({ "kind": "robot", "phrase": "zzq máy" }),
            "kind",
            "invalid_choice",
        ),
        (json!({ "phrase": "zzq máy" }), "kind", "required"),
    ];
    for (body, field, code) in cases {
        let res = create(&app, &boss.token, body.clone()).await;
        assert_field(&res, field, code);
    }

    // Unknown fields and wrong types are malformed JSON.
    for body in [
        json!({ "kind": "stopword", "phrase": "zzq lạ", "role": "admin" }),
        json!({ "kind": "stopword", "phrase": 3 }),
    ] {
        let res = create(&app, &boss.token, body).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.text);
        assert_eq!(res.body["error"]["code"], "invalid_json");
    }

    // None of the rejected bodies was stored.
    assert_eq!(list(&app, &boss.token, "q=zzq").await.body["total"], 0);

    // Valid entries of every kind.
    for body in [
        json!({ "kind": "gift", "phrase": "zzq quà", "gift_name": "Quà", "tags": ["vui"] }),
        json!({ "kind": "context", "phrase": "zzq vui", "tags": ["vui vẻ"] }),
        json!({ "kind": "intensity", "phrase": "zzq mê" }),
        json!({ "kind": "negation", "phrase": "zzq không" }),
        json!({ "kind": "stopword", "phrase": "zzq nhé" }),
        json!({ "kind": "alias", "phrase": "zzqiu", "replacement": "Người  yêu" }),
        // `null` tags count as no tags.
        json!({ "kind": "context", "phrase": "zzq rỗng", "tags": null }),
    ] {
        let res = create(&app, &boss.token, body.clone()).await;
        assert_eq!(res.status, StatusCode::CREATED, "{body}: {}", res.text);
        assert!(res.body["tags"].is_array(), "{}", res.text);
    }

    // Same kind and phrase (after normalisation): 409; another kind is fine.
    let res = create(
        &app,
        &boss.token,
        json!({ "kind": "stopword", "phrase": " ZZQ  Nhé!" }),
    )
    .await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.text);
    assert_eq!(res.body["error"]["code"], "keyword_exists");
    let res = create(
        &app,
        &boss.token,
        json!({ "kind": "intensity", "phrase": "zzq nhé" }),
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
}

#[sqlx::test]
async fn update_and_delete_answer_404_and_409(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;
    let first = create(
        &app,
        &boss.token,
        json!({ "kind": "stopword", "phrase": "zzq một" }),
    )
    .await;
    let second = create(
        &app,
        &boss.token,
        json!({ "kind": "stopword", "phrase": "zzq hai" }),
    )
    .await;
    let second_id = second.body["id"].as_str().expect("id").to_owned();
    assert_eq!(first.status, StatusCode::CREATED);

    let patch = |id: String, body: Value| {
        let app = &app;
        let token = boss.token.clone();
        async move {
            app.patch(&format!("{KEYWORDS}/{id}"))
                .bearer(&token)
                .json(&body)
                .send()
                .await
        }
    };

    let res = patch(
        second_id.clone(),
        json!({ "kind": "stopword", "phrase": "zzq một" }),
    )
    .await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.text);
    assert_eq!(res.body["error"]["code"], "keyword_exists");

    let res = patch(
        second_id.clone(),
        json!({ "kind": "gift", "phrase": "zzq hai" }),
    )
    .await;
    assert_field(&res, "gift_name", "required");

    for id in [Uuid::from_u128(9).to_string(), "not-a-uuid".to_owned()] {
        let res = patch(
            id.clone(),
            json!({ "kind": "stopword", "phrase": "zzq ba" }),
        )
        .await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{id}: {}", res.text);
        let res = app
            .delete(&format!("{KEYWORDS}/{id}"))
            .bearer(&boss.token)
            .send()
            .await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{id}: {}", res.text);
    }

    let res = app
        .delete(&format!("{KEYWORDS}/{second_id}"))
        .bearer(&boss.token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    let res = app
        .delete(&format!("{KEYWORDS}/{second_id}"))
        .bearer(&boss.token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.text);
    assert_eq!(
        phrases(&list(&app, &boss.token, "q=zzq").await),
        ["zzq một"]
    );
}

#[sqlx::test]
async fn list_filters_by_kind_and_prefix_and_paginates(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;
    for (kind, phrase) in [
        ("context", "zzq an"),
        ("context", "zzq bê"),
        ("context", "zzq nến"),
        ("stopword", "zzq cơ"),
        ("stopword", "zzq dê"),
    ] {
        let res = create(&app, &boss.token, json!({ "kind": kind, "phrase": phrase })).await;
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    }

    let all = list(&app, &boss.token, "q=zzq").await;
    assert_eq!(all.status, StatusCode::OK, "{}", all.text);
    assert_eq!(all.body["total"], 5);
    assert_eq!(all.body["page"], 1);
    assert_eq!(all.body["per_page"], 50);
    // Ordered by phrase.
    assert_eq!(
        phrases(&all),
        ["zzq an", "zzq bê", "zzq cơ", "zzq dê", "zzq nến"]
    );
    let item = &all.body["items"][0];
    let mut keys: Vec<&str> = item
        .as_object()
        .expect("object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["gift_name", "id", "kind", "phrase", "replacement", "tags"]
    );

    // `q` is normalised like a phrase: case, spaces, NFD.
    for (q, expected) in [
        ("ZZQ", 5),
        ("  zzq ", 5),
        ("Zzq  B", 1),
        ("zzq ne\u{0302}\u{0301}n", 1),
    ] {
        let res = list(&app, &boss.token, &format!("q={}", enc(q))).await;
        assert_eq!(res.status, StatusCode::OK, "{q}: {}", res.text);
        assert_eq!(res.body["total"], expected, "{q}: {}", res.text);
    }
    // A prefix, not a substring.
    assert_eq!(list(&app, &boss.token, "q=zq").await.body["total"], 0);
    assert_eq!(list(&app, &boss.token, "q=zzq%20x").await.body["total"], 0);

    let contexts = list(&app, &boss.token, "kind=context&q=zzq").await;
    assert_eq!(contexts.body["total"], 3);
    assert!(
        contexts.body["items"]
            .as_array()
            .expect("items")
            .iter()
            .all(|item| item["kind"] == "context")
    );

    let page_two = list(&app, &boss.token, "q=zzq&per_page=2&page=2").await;
    assert_eq!(page_two.body["total"], 5);
    assert_eq!(page_two.body["page"], 2);
    assert_eq!(page_two.body["per_page"], 2);
    assert_eq!(phrases(&page_two), ["zzq cơ", "zzq dê"]);
    let page_three = list(&app, &boss.token, "q=zzq&per_page=2&page=3").await;
    assert_eq!(phrases(&page_three), ["zzq nến"]);
    let past_end = list(&app, &boss.token, "q=zzq&per_page=2&page=4").await;
    assert_eq!(past_end.status, StatusCode::OK);
    assert!(phrases(&past_end).is_empty());

    // Without filters the seed is listed too.
    let seeded = list(&app, &boss.token, "kind=gift&per_page=100").await;
    assert!(seeded.body["total"].as_i64().expect("total") > 10);

    assert_field(
        &list(&app, &boss.token, "per_page=101").await,
        "per_page",
        "out_of_range",
    );
    assert_field(
        &list(&app, &boss.token, "page=0").await,
        "page",
        "out_of_range",
    );
    assert_field(
        &list(&app, &boss.token, "page=abc").await,
        "page",
        "invalid",
    );
    assert_field(&list(&app, &boss.token, "page=-1").await, "page", "invalid");
    assert_field(
        &list(&app, &boss.token, "kind=robot").await,
        "kind",
        "invalid_choice",
    );
    assert_eq!(
        list(&app, &boss.token, "per_page=100").await.status,
        StatusCode::OK
    );
    // A query string that cannot be read at all (DECISIONS #28).
    let res = list(&app, &boss.token, "page=1&page=2").await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.text);
    assert_eq!(res.body["error"]["code"], "invalid_query");
}

#[sqlx::test]
async fn unrecognized_list_shows_only_phrases_from_three_users(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;
    let users = three_users_write(&app, "u", "muốn nến sáp ong").await;
    // The same user again does not raise the count.
    add_wish(&app, &users[0].token, "mình muốn nến sáp ong lắm").await;
    // Only one user wrote this.
    add_wish(&app, &users[1].token, "mình bị trầm cảm").await;

    let res = unrecognized(&app, &boss.token).await;
    let item = entry(&res, "nến sáp ong").expect("listed");
    assert_eq!(item["user_count"], 3);
    assert!(
        !res.text.contains("trầm"),
        "one user's phrase is hidden: {}",
        res.text
    );
    assert_eq!(res.body["total"], 1);
    assert_eq!(res.body["page"], 1);
    assert_eq!(res.body["per_page"], 100);

    assert_field(
        &app.get(&format!("{UNRECOGNIZED}?per_page=0"))
            .bearer(&boss.token)
            .send()
            .await,
        "per_page",
        "out_of_range",
    );
    // There is no way to lower the threshold from the client.
    let res = app
        .get(&format!("{UNRECOGNIZED}?min_users=1&min_distinct_users=1"))
        .bearer(&boss.token)
        .send()
        .await;
    assert!(!res.text.contains("trầm"), "{}", res.text);
}

#[sqlx::test]
async fn unrecognized_list_never_contains_full_sentences_or_user_ids(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;
    let sentence = "dạo này mình buồn muốn nến sáp ong cho người ấy";
    let users = three_users_write(&app, "secret", sentence).await;

    let res = unrecognized(&app, &boss.token).await;
    assert!(!phrases(&res).is_empty(), "{}", res.text);
    assert!(!res.text.contains(sentence), "{}", res.text);
    assert!(!res.text.contains("@example.com"), "{}", res.text);
    for u in &users {
        assert!(!res.text.contains(&u.id.to_string()), "{}", res.text);
        assert!(
            !res.text.contains(&u.id.simple().to_string()),
            "{}",
            res.text
        );
    }
    for item in res.body["items"].as_array().expect("items") {
        let mut keys: Vec<&str> = item
            .as_object()
            .expect("object")
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();
        assert_eq!(keys, ["id", "phrase", "user_count"], "{item}");
        let phrase = item["phrase"].as_str().expect("phrase");
        assert!(phrase.split(' ').count() <= 3, "{phrase}");
    }
}

#[sqlx::test]
async fn dismiss_removes_entry(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;
    three_users_write(&app, "u", "muốn nến sáp ong").await;
    let res = unrecognized(&app, &boss.token).await;
    let id = entry(&res, "nến sáp ong").expect("listed")["id"]
        .as_str()
        .expect("id")
        .to_owned();

    let res = app
        .delete(&format!("{UNRECOGNIZED}/{id}"))
        .bearer(&boss.token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    assert!(entry(&unrecognized(&app, &boss.token).await, "nến sáp ong").is_none());

    for id in [id, "not-a-uuid".to_owned()] {
        let res = app
            .delete(&format!("{UNRECOGNIZED}/{id}"))
            .bearer(&boss.token)
            .send()
            .await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{id}: {}", res.text);
    }
    // Dismissing does not add the phrase to the dictionary.
    assert_eq!(
        list(&app, &boss.token, &format!("q={}", enc("nến sáp")))
            .await
            .body["total"],
        0
    );
}

#[sqlx::test]
async fn adding_phrase_to_dictionary_removes_it_from_unrecognized(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let boss = admin(&app, &pool, "boss@example.com").await;
    three_users_write(&app, "a", "muốn nến sáp ong").await;
    three_users_write(&app, "b", "muon nen sap ong").await;
    three_users_write(&app, "c", "muốn gối ôm").await;
    let res = unrecognized(&app, &boss.token).await;
    assert!(entry(&res, "nến sáp ong").is_some(), "{}", res.text);
    assert!(entry(&res, "nen sap ong").is_some(), "{}", res.text);
    assert!(entry(&res, "gối ôm").is_some(), "{}", res.text);

    let res = create(
        &app,
        &boss.token,
        json!({ "kind": "gift", "phrase": "nến sáp ong", "gift_name": "Nến sáp ong" }),
    )
    .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);

    let res = unrecognized(&app, &boss.token).await;
    assert!(entry(&res, "nến sáp ong").is_none(), "{}", res.text);
    // The unaccented spelling is now recognised too, so it leaves as well.
    assert!(entry(&res, "nen sap ong").is_none(), "{}", res.text);
    assert!(entry(&res, "gối ôm").is_some(), "{}", res.text);

    // Updating a keyword to a listed phrase removes that phrase too.
    let other = create(
        &app,
        &boss.token,
        json!({ "kind": "stopword", "phrase": "zzq tạm" }),
    )
    .await;
    let id = other.body["id"].as_str().expect("id").to_owned();
    let res = app
        .patch(&format!("{KEYWORDS}/{id}"))
        .bearer(&boss.token)
        .json(&json!({ "kind": "stopword", "phrase": "gối ôm" }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert!(phrases(&unrecognized(&app, &boss.token).await).is_empty());
}
