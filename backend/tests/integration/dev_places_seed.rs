//! The development place seed `backend/seeds/dev_places.sql` (plan 3
//! Task 19, P47). Every row must pass the place rules: the repository
//! re-checks each row it reads and answers 500 for one that breaks them.
//! Loading the file twice must not fail or add anything.

use std::collections::BTreeMap;

use axum::http::StatusCode;
use serde_json::Value;
use sqlx::PgPool;

use datenaow::modules::places::domain::search_key;
use datenaow::modules::users::domain::{Email, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use datenaow::shared::actor::Role;

use crate::common::{TestApp, TestResponse};

const SEED: &str = include_str!("../../seeds/dev_places.sql");
const PASSWORD: &str = "correct horse battery";

const NAMES: [&str; 12] = [
    "Bowling Vòng Xoay (mẫu)",
    "Bún Chả Phố Cũ (mẫu)",
    "Cà phê Gác Mây (mẫu)",
    "Cà phê Sân Vườn Lá (mẫu)",
    "Cà phê Ven Sông Chiều (mẫu)",
    "Lẩu Nấm Bếp Nhà (mẫu)",
    "Nướng Sân Gạch (mẫu)",
    "Quán Vang Hiên Nhỏ (mẫu)",
    "Rạp Phim Góc Phố (mẫu)",
    "Sân Thượng Sao Đêm (mẫu)",
    "Tiệm Nến Thơm Hoa Khô (mẫu)",
    "Xưởng Gốm Nhỏ (mẫu)",
];

/// Opening-hour rows the seed writes: 11 places with hours, one without.
const HOUR_ROWS: i64 = 81;

async fn load_seed(pool: &PgPool) {
    sqlx::raw_sql(SEED)
        .execute(pool)
        .await
        .expect("dev_places.sql loads");
}

async fn token(app: &TestApp, email: &str) -> String {
    let res = app.register(email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["access_token"]
        .as_str()
        .expect("access_token")
        .to_owned()
}

/// Every item of a 200 list answer, after checking `total`.
fn items(res: &TestResponse, total: usize) -> Vec<Value> {
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["total"], total, "{}", res.text);
    let items = res.body["items"].as_array().expect("items").clone();
    assert_eq!(items.len(), total, "{}", res.text);
    items
}

fn sorted_names(items: &[Value]) -> Vec<String> {
    let mut names: Vec<String> = items
        .iter()
        .map(|item| item["name"].as_str().expect("name").to_owned())
        .collect();
    names.sort();
    names
}

fn expected_names() -> Vec<String> {
    let mut names: Vec<String> = NAMES.iter().map(|n| (*n).to_owned()).collect();
    names.sort();
    names
}

async fn hour_rows(pool: &PgPool) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM place_opening_hours")
        .fetch_one(pool)
        .await
        .expect("count hours")
}

#[sqlx::test]
async fn dev_places_seed_is_valid(pool: PgPool) {
    load_seed(&pool).await;
    load_seed(&pool).await;
    assert_eq!(
        hour_rows(&pool).await,
        HOUR_ROWS,
        "second load adds nothing"
    );

    let app = TestApp::new(pool.clone());
    let user = token(&app, "user@example.com").await;
    let admin = token(&app, "boss@example.com").await;
    assert!(
        PgUserRepository::new(pool.clone())
            .set_role(
                &Email::parse("boss@example.com").expect("valid email"),
                Role::Admin,
            )
            .await
            .expect("set_role runs")
    );

    // Public search: all 12 places are visible.
    let res = app
        .get("/api/v1/places?per_page=100")
        .bearer(&user)
        .send()
        .await;
    assert_eq!(sorted_names(&items(&res, 12)), expected_names());

    // Admin list: same 12, none hidden.
    let res = app
        .get("/api/v1/admin/places?per_page=100")
        .bearer(&admin)
        .send()
        .await;
    let admin_items = items(&res, 12);
    assert_eq!(sorted_names(&admin_items), expected_names());
    let by_name: BTreeMap<&str, &Value> = admin_items
        .iter()
        .map(|item| (item["name"].as_str().expect("name"), item))
        .collect();
    assert!(admin_items.iter().all(|item| item["hidden"] == false));

    // The stored text is already in the form the API writes: the answer
    // (validated, normalised fields) equals the raw row, and `search_text`
    // is the search key of name, address and district.
    let rows: Vec<(String, String, String, Vec<String>, String)> =
        sqlx::query_as("SELECT name, address, district, tags, search_text FROM places")
            .fetch_all(&pool)
            .await
            .expect("read places");
    assert_eq!(rows.len(), 12);
    for (name, address, district, tags, search_text) in &rows {
        let item = by_name
            .get(name.as_str())
            .unwrap_or_else(|| panic!("{name} is stored in normalised form"));
        assert_eq!(item["address"], address.as_str(), "{name}");
        assert_eq!(item["district"], district.as_str(), "{name}");
        assert_eq!(item["tags"], serde_json::json!(tags), "{name}: tags");
        assert_eq!(
            search_text,
            &search_key(&format!("{name} {address} {district}")),
            "{name}: search_text"
        );
    }

    // The hour shapes the seed is meant to cover.
    let hours = |name: &str| {
        by_name[name]["opening_hours"]
            .as_array()
            .expect("hours")
            .clone()
    };
    let overnight = hours("Sân Thượng Sao Đêm (mẫu)");
    assert_eq!(overnight.len(), 7);
    assert!(
        overnight
            .iter()
            .all(|h| h["opens_at"] == "18:00" && h["closes_at"] == "02:00")
    );
    let lunch_break = hours("Bún Chả Phố Cũ (mẫu)");
    assert_eq!(lunch_break.len(), 12, "two ranges, Monday to Saturday");
    assert!(hours("Rạp Phim Góc Phố (mẫu)").is_empty(), "hours unknown");

    // Reloading never puts back hours an admin removed from a seeded place.
    sqlx::query(
        "DELETE FROM place_opening_hours WHERE place_id = 'de5eed00-0000-4000-8000-000000000001'",
    )
    .execute(&pool)
    .await
    .expect("delete hours");
    load_seed(&pool).await;
    assert_eq!(hour_rows(&pool).await, HOUR_ROWS - 7);
}
