//! Place search for signed-in users and the `PlaceCatalog` read service
//! (plan 3 Task 2, P39, P43, P44, DECISIONS #28).

use std::collections::BTreeSet;

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::users::domain::{Email, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use datenaow::shared::actor::Role;

use crate::common::{TestApp, TestResponse};

const PASSWORD: &str = "correct horse battery";
const ADMIN_PLACES: &str = "/api/v1/admin/places";
const PLACES: &str = "/api/v1/places";

async fn token(app: &TestApp, email: &str) -> String {
    let res = app.register(email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["access_token"]
        .as_str()
        .expect("access_token")
        .to_owned()
}

/// A plain user's token and an admin's token.
async fn tokens(app: &TestApp, pool: &PgPool) -> (String, String) {
    let user = token(app, "user@example.com").await;
    let admin = token(app, "boss@example.com").await;
    let changed = PgUserRepository::new(pool.clone())
        .set_role(
            &Email::parse("boss@example.com").expect("valid email"),
            Role::Admin,
        )
        .await
        .expect("set_role runs");
    assert!(changed);
    (user, admin)
}

fn place_body(name: &str, address: &str, district: &str) -> Value {
    json!({
        "name": name,
        "address": address,
        "district": district,
        "lat": 10.7725,
        "lng": 106.698,
        "price_min_vnd": 50000,
        "price_max_vnd": 120000,
        "rating": 4.5,
        "category": "food",
        "tags": ["ấm cúng"],
        "opening_hours": [{ "weekday": 0, "opens_at": "06:00", "closes_at": "22:00" }]
    })
}

async fn add(app: &TestApp, admin: &str, name: &str, address: &str, district: &str) -> String {
    let res = app
        .post(ADMIN_PLACES)
        .bearer(admin)
        .json(&place_body(name, address, district))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["id"].as_str().expect("id").to_owned()
}

async fn hide(app: &TestApp, admin: &str, id: &str) {
    let res = app
        .post(&format!("{ADMIN_PLACES}/{id}/hide"))
        .bearer(admin)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
}

async fn search(app: &TestApp, token: &str, query: &str) -> TestResponse {
    app.get(&format!("{PLACES}?{query}"))
        .bearer(token)
        .send()
        .await
}

fn names(res: &TestResponse) -> Vec<String> {
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res.body["items"]
        .as_array()
        .unwrap_or_else(|| panic!("no items: {}", res.text))
        .iter()
        .map(|item| item["name"].as_str().expect("name").to_owned())
        .collect()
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

fn assert_field(res: &TestResponse, field: &str, code: &str) {
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.text);
    assert_eq!(res.body["error"]["code"], "validation_error");
    let codes = res.body["error"]["fields"][field]
        .as_array()
        .unwrap_or_else(|| panic!("no `{field}` errors: {}", res.text));
    assert!(
        codes.iter().any(|c| c == code),
        "`{field}` lacks `{code}`: {}",
        res.text
    );
}

#[sqlx::test]
async fn search_matches_without_accents(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (user, admin) = tokens(&app, &pool).await;
    add(&app, &admin, "Phở Hòa", "260C Pasteur", "Quận 3").await;
    add(&app, &admin, "Bún Chả Hà Nội", "12 Lê Lợi", "Quận 1").await;
    add(
        &app,
        &admin,
        "Cơm Tấm Ba Ghiền",
        "84 Đặng Văn Ngữ",
        "Phú Nhuận",
    )
    .await;

    for q in ["pho", "PHỞ", "Phở  Hòa", "pho hoa", "hòa", "pasteur"] {
        let res = search(&app, &user, &format!("q={}", enc(q))).await;
        assert_eq!(names(&res), ["Phở Hòa"], "q = {q}");
        assert_eq!(res.headers["cache-control"], "no-store");
    }
    // Address and district are searched too, still without accents.
    assert_eq!(
        names(&search(&app, &user, "q=le%20loi").await),
        ["Bún Chả Hà Nội"]
    );
    assert_eq!(
        names(&search(&app, &user, "q=dang%20van").await),
        ["Cơm Tấm Ba Ghiền"]
    );
    assert_eq!(
        names(&search(&app, &user, &format!("q={}", enc("phú nhuận"))).await),
        ["Cơm Tấm Ba Ghiền"]
    );
    assert!(names(&search(&app, &user, "q=pizza").await).is_empty());

    // No `q` (or a blank one) lists every visible place, ordered by name.
    let all = search(&app, &user, "").await;
    assert_eq!(
        names(&all),
        ["Bún Chả Hà Nội", "Cơm Tấm Ba Ghiền", "Phở Hòa"]
    );
    assert_eq!(all.body["total"], 3);
    assert_eq!(names(&search(&app, &user, "q=%20%20").await).len(), 3);
}

#[sqlx::test]
async fn search_filters_by_district_and_paginates(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (user, admin) = tokens(&app, &pool).await;
    add(&app, &admin, "Quán A", "1 Nguyễn Huệ", "Quận 1").await;
    add(&app, &admin, "Quán B", "2 Nguyễn Huệ", "Quận 1").await;
    add(&app, &admin, "Quán C", "3 Võ Văn Tần", "Quận 3").await;

    let q1 = search(&app, &user, &format!("district={}", enc("Quận 1"))).await;
    assert_eq!(names(&q1), ["Quán A", "Quán B"]);
    // Exact match: no accent folding or partial match on the district.
    assert!(names(&search(&app, &user, "district=quan%201").await).is_empty());
    assert!(names(&search(&app, &user, &format!("district={}", enc("Quận"))).await).is_empty());

    let both = search(
        &app,
        &user,
        &format!("q=nguyen&district={}&per_page=1&page=2", enc("Quận 1")),
    )
    .await;
    assert_eq!(names(&both), ["Quán B"]);
    assert_eq!(both.body["total"], 2);
    assert_eq!(both.body["page"], 2);
    assert_eq!(both.body["per_page"], 1);
}

#[sqlx::test]
async fn search_escapes_like_wildcards(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (user, admin) = tokens(&app, &pool).await;
    add(
        &app,
        &admin,
        "Cafe 100% Arabica",
        "5 Hai Bà Trưng",
        "Quận 1",
    )
    .await;
    add(&app, &admin, "Trà Sữa Mây", "7 Lý Tự Trọng", "Quận 1").await;

    // `%`, `_` and `\` are punctuation: they normalise to nothing, so a `q`
    // made only of them is rejected instead of matching every place.
    for q in ["%", "_", "\\", "%_%", "%%"] {
        let res = search(&app, &user, &format!("q={}", enc(q))).await;
        assert_field(&res, "q", "invalid");
    }
    // Inside other text they are ignored like any punctuation.
    assert_eq!(
        names(&search(&app, &user, &format!("q={}", enc("100%"))).await),
        ["Cafe 100% Arabica"]
    );
    assert_eq!(
        names(&search(&app, &user, &format!("q={}", enc("tra_sua"))).await),
        ["Trà Sữa Mây"]
    );
}

#[sqlx::test]
async fn hidden_places_are_not_searchable(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (user, admin) = tokens(&app, &pool).await;
    add(&app, &admin, "Quán Đang Mở", "1 Pasteur", "Quận 1").await;
    let hidden = add(&app, &admin, "Quán Tạm Nghỉ", "2 Pasteur", "Quận 1").await;
    hide(&app, &admin, &hidden).await;

    assert!(names(&search(&app, &user, "q=tam%20nghi").await).is_empty());
    let all = search(&app, &user, "q=pasteur").await;
    assert_eq!(names(&all), ["Quán Đang Mở"]);
    assert_eq!(all.body["total"], 1);
    // An admin searching as a user does not see it either.
    assert!(names(&search(&app, &admin, "q=tam%20nghi").await).is_empty());
}

#[sqlx::test]
async fn place_card_has_no_coordinates(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (user, admin) = tokens(&app, &pool).await;
    let id = add(&app, &admin, "Phở Hòa", "260C Pasteur", "Quận 3").await;

    let res = search(&app, &user, "").await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let card = &res.body["items"][0];
    let keys: BTreeSet<&str> = card
        .as_object()
        .expect("card is an object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        BTreeSet::from([
            "id",
            "name",
            "address",
            "district",
            "price_min_vnd",
            "price_max_vnd",
            "rating",
            "category",
            "tags",
            "photo_url"
        ]),
        "{card}"
    );
    assert_eq!(card["id"], id.as_str());
    assert_eq!(card["rating"], 4.5);
    assert_eq!(card["tags"], json!(["ấm cúng"]));
    assert_eq!(card["photo_url"], Value::Null);
    for needle in ["10.7725", "106.698", "\"lat\"", "\"lng\""] {
        assert!(!res.text.contains(needle), "leaks {needle}: {}", res.text);
    }
}

#[sqlx::test]
async fn invalid_query_uses_decision_28_errors(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (user, _) = tokens(&app, &pool).await;

    let anonymous = app.get(PLACES).send().await;
    assert_eq!(
        anonymous.status,
        StatusCode::UNAUTHORIZED,
        "{}",
        anonymous.text
    );
    assert_eq!(anonymous.headers["cache-control"], "no-store");

    let res = search(&app, &user, "per_page=0").await;
    assert_field(&res, "per_page", "out_of_range");
    assert_eq!(res.headers["cache-control"], "no-store");
    let res = search(&app, &user, "per_page=abc&page=-1").await;
    assert_field(&res, "per_page", "invalid");
    assert_field(&res, "page", "invalid");
    let res = search(&app, &user, &format!("q={}", "a".repeat(61))).await;
    assert_field(&res, "q", "too_long");
    // 60 characters after normalisation are fine.
    let res = search(&app, &user, &format!("q={}", "a".repeat(60))).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let res = search(&app, &user, &format!("district={}", "a".repeat(51))).await;
    assert_field(&res, "district", "too_long");

    let res = search(&app, &user, "q=a&q=b").await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.text);
    assert_eq!(res.body["error"]["code"], "invalid_query");
}

#[sqlx::test]
async fn place_catalog_reads_visible_places_and_any_place_by_id(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let (_, admin) = tokens(&app, &pool).await;
    let open = add(&app, &admin, "Quán Mở", "1 Pasteur", "Quận 1").await;
    let other = add(&app, &admin, "Quán Khác", "3 Pasteur", "Quận 1").await;
    let closed = add(&app, &admin, "Quán Ẩn", "2 Pasteur", "Quận 1").await;
    hide(&app, &admin, &closed).await;
    let (open, other, closed): (Uuid, Uuid, Uuid) = (
        open.parse().expect("uuid"),
        other.parse().expect("uuid"),
        closed.parse().expect("uuid"),
    );

    let catalog = &app.state.places.catalog;

    let visible = catalog.visible_places().await.expect("visible places");
    let ids: BTreeSet<Uuid> = visible.iter().map(|p| p.id).collect();
    assert_eq!(ids, BTreeSet::from([open, other]));
    let place = visible.iter().find(|p| p.id == open).expect("open place");
    assert!(!place.hidden);
    assert_eq!(place.fields.name, "Quán Mở");
    assert_eq!(place.fields.area, "Quận 1");
    assert_eq!(place.fields.rating_x10, 45);
    assert_eq!(place.fields.hours.ranges.len(), 1, "hours are loaded");

    assert_eq!(
        catalog
            .visible_by_id(open)
            .await
            .expect("lookup")
            .map(|p| p.id),
        Some(open)
    );
    assert!(
        catalog
            .visible_by_id(closed)
            .await
            .expect("lookup")
            .is_none()
    );
    assert!(
        catalog
            .visible_by_id(Uuid::new_v4())
            .await
            .expect("lookup")
            .is_none()
    );

    // `by_ids` includes hidden places (chat cards) and skips unknown ids.
    let found = catalog
        .by_ids(&[closed, open, Uuid::new_v4()])
        .await
        .expect("by ids");
    let found: BTreeSet<(Uuid, bool)> = found.iter().map(|p| (p.id, p.hidden)).collect();
    assert_eq!(found, BTreeSet::from([(open, false), (closed, true)]));
    let hidden = catalog.by_ids(&[closed]).await.expect("by ids");
    assert_eq!(hidden[0].fields.hours.ranges.len(), 1);
    assert!(catalog.by_ids(&[]).await.expect("by ids").is_empty());
}
