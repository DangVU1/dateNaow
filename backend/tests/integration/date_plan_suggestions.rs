//! Place suggestions for a date plan (plan 3 Task 6):
//! `GET /api/v1/date-plans/{id}/suggestions` ranks the visible catalogue
//! around the people's locations with the rules of spec §7.1 (P34), the
//! viewer's own notes and the configured weights, and answers place cards
//! only: no score, distance, coordinates or midpoint (P33).
//!
//! The `TestApp` clock starts at 2026-11-25T09:00:00Z (a Wednesday). Plans
//! here start three days later, Saturday 2026-11-28 09:00 UTC, which is
//! 16:00 in Vietnam.

use std::collections::BTreeSet;

use axum::http::{StatusCode, header};
use chrono::{Duration, NaiveTime};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::places::domain::{
    Category, DayRange, PlaceFields, PlaceInput, PlaceRepository, Weights,
};
use datenaow::modules::places::infrastructure::PgPlaceRepository;

use crate::common::{TestApp, TestResponse, default_start, test_config};

const PASSWORD: &str = "correct horse battery";
/// Where the viewer is in most tests (already two decimals, so stored as
/// given).
const ORIGIN: (f64, f64) = (10.77, 106.70);
/// Kilometres per degree of latitude (haversine, R = 6371.0088 km).
const KM_PER_DEGREE: f64 = 111.195;

/// The keys of a suggested place card, and nothing else.
const CARD_KEYS: [&str; 10] = [
    "address",
    "category",
    "district",
    "id",
    "name",
    "photo_url",
    "price_min_vnd",
    "price_max_vnd",
    "rating",
    "tags",
];

async fn token(app: &TestApp, email: &str) -> String {
    let res = app.register(email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["access_token"]
        .as_str()
        .expect("access_token is a string")
        .to_owned()
}

/// A plan of `mode` starting on Saturday 16:00 Vietnam time; its id.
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

async fn set_location(app: &TestApp, token: &str, plan: &str, body: Value) {
    let res = app
        .put(&format!("/api/v1/date-plans/{plan}/my-location"))
        .bearer(token)
        .json(&body)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
}

async fn at_origin(app: &TestApp, token: &str, plan: &str) {
    set_location(
        app,
        token,
        plan,
        json!({ "lat": ORIGIN.0, "lng": ORIGIN.1 }),
    )
    .await;
}

async fn suggestions(app: &TestApp, token: &str, plan: &str) -> TestResponse {
    app.get(&format!("/api/v1/date-plans/{plan}/suggestions"))
        .bearer(token)
        .send()
        .await
}

/// The names of the suggested places, in order; panics unless 200.
async fn names(app: &TestApp, token: &str, plan: &str) -> Vec<String> {
    let res = suggestions(app, token, plan).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res.body["items"]
        .as_array()
        .unwrap_or_else(|| panic!("no items: {}", res.text))
        .iter()
        .map(|item| item["name"].as_str().expect("name").to_owned())
        .collect()
}

/// A place to store: 4.5★, 100k-200k per person, no tags, unknown hours,
/// at the origin.
fn input(name: &str) -> PlaceInput {
    PlaceInput {
        name: name.to_owned(),
        address: "1 Pasteur".to_owned(),
        area: "Quận 1".to_owned(),
        lat: ORIGIN.0,
        lng: ORIGIN.1,
        price_min_vnd: 100_000,
        price_max_vnd: 200_000,
        rating_x10: 45,
        category: Category::Cafe,
        tags: Vec::new(),
        hours: Vec::new(),
    }
}

/// `km` due north of the origin.
fn north(mut place: PlaceInput, km: f64) -> PlaceInput {
    place.lat = ORIGIN.0 + km / KM_PER_DEGREE;
    place
}

fn rated(mut place: PlaceInput, rating_x10: i16) -> PlaceInput {
    place.rating_x10 = rating_x10;
    place
}

fn priced(mut place: PlaceInput, min: i64, max: i64) -> PlaceInput {
    place.price_min_vnd = min;
    place.price_max_vnd = max;
    place
}

/// Open every day from `opens` to `closes` o'clock, Vietnam time.
fn open_daily(mut place: PlaceInput, opens: u32, closes: u32) -> PlaceInput {
    let time = |h| NaiveTime::from_hms_opt(h, 0, 0).expect("time");
    place.hours = (0..=6)
        .map(|weekday| DayRange {
            weekday,
            opens_at: time(opens),
            closes_at: time(closes),
        })
        .collect();
    place
}

async fn store(pool: &PgPool, place: PlaceInput) -> Uuid {
    let fields = PlaceFields::validate(&place).expect("valid place");
    PgPlaceRepository::new(pool.clone())
        .create(&fields)
        .await
        .expect("store place")
        .id
}

// ------------------------------------------------------------------ rules

#[sqlx::test]
async fn suggestions_follow_budget_hours_and_rating_rules(pool: PgPool) {
    // Budget 500k: `min × 2 ≤ 500k`. Start: Saturday 16:00 Vietnam time
    // (09:00 UTC). Four places pass radius, budget and hours, three of
    // them rated 4.0★ or more, so the 3.5★ one is dropped (P34 step 5).
    for place in [
        // 3.8 + 2 × 0.8 + 0.6 = 6.0. Opens at 15:00: open only if the
        // start is read in Vietnam time, not UTC.
        open_daily(rated(north(input("Bình Minh"), 1.0), 48), 15, 23),
        // 3.2 + 2 × 0.6 + 0.8 = 5.2
        rated(
            priced(north(input("Cao Nguyên"), 2.0), 150_000, 250_000),
            42,
        ),
        // 4.0★ exactly is good: 3.0 + 2 × 0.4 + 0.5 = 4.3
        rated(priced(north(input("Hoa Sen"), 3.0), 100_000, 150_000), 40),
        // 300k × 2 > 500k.
        rated(priced(north(input("Đắt Quá"), 0.5), 300_000, 400_000), 50),
        // Closed at 16:00.
        open_daily(rated(north(input("Đóng Cửa"), 0.5), 49), 6, 10),
        // Below the 4.0★ threshold.
        rated(north(input("Điểm Thấp"), 0.5), 35),
    ] {
        store(&pool, place).await;
    }
    let app = TestApp::new(pool);
    let an = token(&app, "an@example.com").await;
    let plan = plan(&app, &an, "surprise").await;
    at_origin(&app, &an, &plan).await;

    assert_eq!(
        names(&app, &an, &plan).await,
        ["Bình Minh", "Cao Nguyên", "Hoa Sen"]
    );
}

#[sqlx::test]
async fn hidden_place_never_suggested(pool: PgPool) {
    let repo = PgPlaceRepository::new(pool.clone());
    let best = store(&pool, rated(input("Tốt Nhất"), 50)).await;
    store(&pool, input("Bình Thường")).await;
    store(&pool, north(input("Xa Hơn"), 1.0)).await;
    let app = TestApp::new(pool);
    let an = token(&app, "an@example.com").await;
    let plan = plan(&app, &an, "surprise").await;
    at_origin(&app, &an, &plan).await;
    // It is a candidate, and the best one.
    assert_eq!(
        names(&app, &an, &plan).await,
        ["Tốt Nhất", "Bình Thường", "Xa Hơn"]
    );

    repo.set_hidden(best, true).await.expect("hide");
    assert_eq!(names(&app, &an, &plan).await, ["Bình Thường", "Xa Hơn"]);
}

#[sqlx::test]
async fn suggestions_response_has_no_distance_or_coordinates(pool: PgPool) {
    store(&pool, input("Một")).await;
    store(&pool, north(input("Hai"), 1.0)).await;
    let app = TestApp::new(pool);
    let an = token(&app, "an@example.com").await;
    let binh = token(&app, "binh@example.com").await;
    app.link(&an, &binh).await;
    let plan = plan(&app, &an, "together").await;
    at_origin(&app, &an, &plan).await;
    set_location(&app, &binh, &plan, json!({ "area": "Quận 3" })).await;

    for viewer in [&an, &binh] {
        let res = suggestions(&app, viewer, &plan).await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.text);
        assert_eq!(res.headers[header::CACHE_CONTROL], "no-store");
        let body = res.body.as_object().expect("object");
        assert_eq!(
            body.keys().map(String::as_str).collect::<Vec<_>>(),
            ["items"],
            "{}",
            res.text
        );
        let items = res.body["items"].as_array().expect("items");
        assert_eq!(items.len(), 2, "{}", res.text);
        for item in items {
            let keys: BTreeSet<&str> = item
                .as_object()
                .expect("card")
                .keys()
                .map(String::as_str)
                .collect();
            assert_eq!(keys, BTreeSet::from(CARD_KEYS), "{}", res.text);
        }
        // Nothing that could locate anyone, under any name.
        let text = res.text.to_lowercase();
        for word in [
            "lat", "lng", "distance", "score", "midpoint", "10.77", "106.7",
            // Bình's chosen area; every card here is in Quận 1.
            "quận 3",
        ] {
            assert!(!text.contains(word), "`{word}` in {}", res.text);
        }
    }
}

#[sqlx::test]
async fn partner_location_moves_the_search_to_the_midpoint(pool: PgPool) {
    // Bình is 30 km north of An; the midpoint is 15 km north of both, so
    // each place is out of the 10 km reach of the other origin.
    store(&pool, input("Gần An")).await;
    store(&pool, north(input("Ở giữa"), 15.0)).await;
    let app = TestApp::new(pool);
    let an = token(&app, "an@example.com").await;
    let binh = token(&app, "binh@example.com").await;
    app.link(&an, &binh).await;
    let plan = plan(&app, &an, "together").await;
    at_origin(&app, &an, &plan).await;
    // Only An has shared: around An.
    assert_eq!(names(&app, &an, &plan).await, ["Gần An"]);

    set_location(&app, &binh, &plan, json!({ "lat": 11.04, "lng": ORIGIN.1 })).await;
    for viewer in [&an, &binh] {
        assert_eq!(names(&app, viewer, &plan).await, ["Ở giữa"]);
    }
}

// ------------------------------------------------------------ personal

#[sqlx::test]
async fn partner_notes_change_viewers_ranking_not_partners(pool: PgPool) {
    // Equal in everything but the tag, so the name decides until a liked
    // tag counts.
    store(&pool, input("A Quán")).await;
    let mut romantic = input("B Quán");
    romantic.tags = vec!["lãng mạn".to_owned()];
    store(&pool, romantic).await;
    let app = TestApp::new(pool);
    let an = token(&app, "an@example.com").await;
    let binh = token(&app, "binh@example.com").await;
    app.link(&an, &binh).await;
    let plan = plan(&app, &an, "together").await;
    at_origin(&app, &an, &plan).await;
    at_origin(&app, &binh, &plan).await;
    for viewer in [&an, &binh] {
        assert_eq!(names(&app, viewer, &plan).await, ["A Quán", "B Quán"]);
    }

    // An's note about Bình: "lãng mạn" is a context keyword of the seeded
    // dictionary, so it becomes a liked tag of An's notes.
    let note = app
        .post("/api/v1/partner-notes")
        .bearer(&an)
        .json(&json!({ "body": "người ấy thích lãng mạn" }))
        .send()
        .await;
    assert_eq!(note.status, StatusCode::CREATED, "{}", note.text);

    assert_eq!(names(&app, &an, &plan).await, ["B Quán", "A Quán"]);
    assert_eq!(names(&app, &binh, &plan).await, ["A Quán", "B Quán"]);
}

#[sqlx::test]
async fn custom_weights_from_config_change_order(pool: PgPool) {
    // Only two places, so the radius widens to 10 km.
    // Default weights: 4 × 1.0 + 2 × 0.7 = 5.4 against 4 × 0.75 + 2 × 0.9
    // = 4.8. Rating 1, distance 10: 1.0 + 7.0 = 8.0 against 0.75 + 9.0.
    store(&pool, rated(north(input("Xa Mà Ngon"), 3.0), 50)).await;
    store(&pool, rated(north(input("Gần Mà Thường"), 1.0), 40)).await;
    let mut config = test_config();
    config.place_weights = Weights {
        rating: 1.0,
        distance: 10.0,
        ..Weights::default()
    };
    let default_app = TestApp::new(pool.clone());
    let custom_app = TestApp::with_config(pool, config);
    let an = token(&default_app, "an@example.com").await;
    let plan = plan(&default_app, &an, "surprise").await;
    at_origin(&default_app, &an, &plan).await;

    assert_eq!(
        names(&default_app, &an, &plan).await,
        ["Xa Mà Ngon", "Gần Mà Thường"]
    );
    assert_eq!(
        names(&custom_app, &an, &plan).await,
        ["Gần Mà Thường", "Xa Mà Ngon"]
    );
}

// --------------------------------------------------------------- errors

#[sqlx::test]
async fn closed_plans_and_missing_locations_are_conflicts(pool: PgPool) {
    store(&pool, input("Một")).await;
    let app = TestApp::new(pool);
    let an = token(&app, "an@example.com").await;
    let binh = token(&app, "binh@example.com").await;
    app.link(&an, &binh).await;
    let plan = plan(&app, &an, "together").await;
    let conflict = |res: &TestResponse, code: &str| {
        assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.text);
        assert_eq!(res.body["error"]["code"], code, "{}", res.text);
        assert_eq!(res.headers[header::CACHE_CONTROL], "no-store");
    };

    conflict(&suggestions(&app, &an, &plan).await, "location_required");
    // Only the partner's location is not enough for the viewer.
    at_origin(&app, &binh, &plan).await;
    conflict(&suggestions(&app, &an, &plan).await, "location_required");
    assert_eq!(names(&app, &binh, &plan).await, ["Một"]);

    let cancelled = app
        .delete(&format!("/api/v1/date-plans/{plan}"))
        .bearer(&an)
        .send()
        .await;
    assert_eq!(
        cancelled.status,
        StatusCode::NO_CONTENT,
        "{}",
        cancelled.text
    );
    conflict(&suggestions(&app, &binh, &plan).await, "plan_closed");
}

#[sqlx::test]
async fn thirty_first_suggestion_in_ten_minutes_is_rate_limited(pool: PgPool) {
    store(&pool, input("Một")).await;
    let app = TestApp::new(pool);
    let an = token(&app, "an@example.com").await;
    let plan = plan(&app, &an, "surprise").await;
    at_origin(&app, &an, &plan).await;
    for _ in 0..30 {
        assert_eq!(names(&app, &an, &plan).await, ["Một"]);
    }
    let limited = suggestions(&app, &an, &plan).await;
    assert_eq!(
        limited.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        limited.text
    );
    let retry_after: u64 = limited.headers[header::RETRY_AFTER]
        .to_str()
        .expect("ascii")
        .parse()
        .expect("seconds");
    assert!((1..=600).contains(&retry_after), "{retry_after}");
}

#[sqlx::test]
async fn suggestions_require_a_token(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token(&app, "an@example.com").await;
    let plan = plan(&app, &an, "surprise").await;
    let res = app
        .get(&format!("/api/v1/date-plans/{plan}/suggestions"))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{}", res.text);
    assert_eq!(res.headers[header::CACHE_CONTROL], "no-store");
}
