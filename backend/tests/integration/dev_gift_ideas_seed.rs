//! The development gift idea seed `backend/seeds/dev_gift_ideas.sql` (plan 4
//! Task 8, P56). Every row must pass the gift idea rules: the admin list
//! answers 500 for a stored row that breaks them, and gift selection skips
//! it. Loading the file twice must not fail, add anything, or undo an
//! admin's change.

use std::collections::BTreeSet;

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;

use datenaow::modules::gifts::domain::{
    GiftIdeaFields, GiftIdeaInput, GiftIdeaRepository, OccasionTag, search_key,
};
use datenaow::modules::gifts::infrastructure::PgGiftIdeaRepository;
use datenaow::modules::users::domain::{Email, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use datenaow::shared::actor::Role;

use crate::common::TestApp;

const SEED: &str = include_str!("../../seeds/dev_gift_ideas.sql");
const PASSWORD: &str = "correct horse battery";
const IDEAS: &str = "/api/v1/admin/gift-ideas";

const NAMES: [&str; 15] = [
    "Album ảnh tự dán (mẫu)",
    "Buổi làm gốm cho hai người (mẫu)",
    "Bó hoa hồng đỏ (mẫu)",
    "Bộ pha cà phê thủ công (mẫu)",
    "Gấu bông ôm ngủ (mẫu)",
    "Hộp nến thơm handmade (mẫu)",
    "Hộp socola trái tim (mẫu)",
    "Hộp trà hoa cúc (mẫu)",
    "Khăn len đan tay (mẫu)",
    "Máy ảnh lấy liền (mẫu)",
    "Nước hoa chai nhỏ (mẫu)",
    "Son lì màu đất (mẫu)",
    "Tai nghe không dây (mẫu)",
    "Vòng tay đôi khắc tên (mẫu)",
    "Đèn cắm trại mini (mẫu)",
];

/// The occasion codes of P56.
const OCCASIONS: [&str; 9] = [
    "valentine",
    "white_valentine",
    "womens_day",
    "vn_womens_day",
    "mens_day",
    "christmas",
    "qixi",
    "birthday",
    "anniversary",
];

/// A raw `gift_ideas` row, without the checks of the repository.
#[derive(sqlx::FromRow)]
struct Row {
    name: String,
    gift_type: Option<String>,
    price_min_vnd: i64,
    price_max_vnd: i64,
    tags: Vec<String>,
    occasions: Vec<String>,
    search_text: String,
}

async fn load_seed(pool: &PgPool) {
    sqlx::raw_sql(SEED)
        .execute(pool)
        .await
        .expect("dev_gift_ideas.sql loads");
}

/// Registers an admin and returns its access token.
async fn admin(app: &TestApp, pool: &PgPool) -> String {
    let res = app.register("boss@example.com", PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    let promoted = PgUserRepository::new(pool.clone())
        .set_role(
            &Email::parse("boss@example.com").expect("valid email"),
            Role::Admin,
        )
        .await
        .expect("set_role runs");
    assert!(promoted);
    res.body["access_token"]
        .as_str()
        .expect("access_token")
        .to_owned()
}

/// All 15 ideas of the admin list, after checking the total.
async fn admin_items(app: &TestApp, token: &str) -> Vec<Value> {
    let res = app
        .get(&format!("{IDEAS}?per_page=100"))
        .bearer(token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["total"], 15, "{}", res.text);
    let items = res.body["items"].as_array().expect("items").clone();
    assert_eq!(items.len(), 15, "{}", res.text);
    items
}

fn item<'a>(items: &'a [Value], id: &str) -> &'a Value {
    items
        .iter()
        .find(|item| item["id"] == id)
        .unwrap_or_else(|| panic!("no idea {id}: {items:?}"))
}

#[sqlx::test]
async fn dev_gift_ideas_seed_is_valid(pool: PgPool) {
    load_seed(&pool).await;
    load_seed(&pool).await;

    let app = TestApp::new(pool.clone());
    let token = admin(&app, &pool).await;
    let expected: BTreeSet<&str> = NAMES.into_iter().collect();

    // Admin list: exactly the 15 ideas, none hidden.
    let items = admin_items(&app, &token).await;
    let names: BTreeSet<&str> = items
        .iter()
        .map(|item| item["name"].as_str().expect("name"))
        .collect();
    assert_eq!(names, expected);
    assert!(items.iter().all(|item| item["hidden"] == false));

    // Gift selection sees all of them: `visible` skips a row that breaks
    // the rules without an error.
    let visible = PgGiftIdeaRepository::new(pool.clone())
        .visible()
        .await
        .expect("visible ideas");
    let names: BTreeSet<&str> = visible.iter().map(|i| i.fields.name.as_str()).collect();
    assert_eq!(visible.len(), 15);
    assert_eq!(names, expected);

    let res = app
        .get("/api/v1/admin/gift-types")
        .bearer(&token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let gift_types: BTreeSet<&str> = res.body["items"]
        .as_array()
        .unwrap_or_else(|| panic!("no items: {}", res.text))
        .iter()
        .map(|name| name.as_str().expect("gift type name"))
        .collect();

    // The raw rows are already in the form the API writes.
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT name, gift_type, price_min_vnd, price_max_vnd, tags, occasions, search_text \
         FROM gift_ideas",
    )
    .fetch_all(&pool)
    .await
    .expect("read gift ideas");
    assert_eq!(rows.len(), 15);
    let mut covered = BTreeSet::new();
    for row in &rows {
        let name = &row.name;
        let fields = GiftIdeaFields::validate(&GiftIdeaInput {
            name: name.clone(),
            gift_type: row.gift_type.clone(),
            price_min_vnd: row.price_min_vnd,
            price_max_vnd: row.price_max_vnd,
            tags: row.tags.clone(),
            occasions: row.occasions.clone(),
        })
        .unwrap_or_else(|errors| panic!("{name}: {errors:?}"));
        assert_eq!(&fields.name, name);
        assert_eq!(fields.gift_type, row.gift_type, "{name}: gift_type");
        assert_eq!(fields.price_min_vnd, row.price_min_vnd, "{name}");
        assert_eq!(fields.price_max_vnd, row.price_max_vnd, "{name}");
        assert_eq!(fields.tags, row.tags, "{name}: tags");
        let codes: Vec<&str> = fields.occasions.iter().map(|o| o.as_str()).collect();
        assert_eq!(codes, row.occasions, "{name}: occasions");
        assert_eq!(row.search_text, search_key(name), "{name}: search_text");
        if let Some(gift_type) = &row.gift_type {
            assert!(
                gift_types.contains(gift_type.as_str()),
                "{name}: `{gift_type}` is not a dictionary gift type: {gift_types:?}"
            );
        }
        covered.extend(row.occasions.iter().map(String::as_str));
    }

    // The shapes the seed is meant to cover.
    assert_eq!(covered, OCCASIONS.into_iter().collect::<BTreeSet<_>>());
    for code in OCCASIONS {
        assert!(code.parse::<OccasionTag>().is_ok(), "{code}");
    }
    assert!(rows.iter().any(|row| row.occasions.is_empty()));
    assert!(rows.iter().any(|row| row.gift_type.is_none()));
    assert!(rows.iter().any(|row| row.gift_type.is_some()));
}

/// Reloading never undoes what an admin did to a seeded idea.
#[sqlx::test]
async fn reloading_the_gift_idea_seed_keeps_admin_changes(pool: PgPool) {
    const EDITED: &str = "de5eed01-0000-4000-8000-000000000001";
    const HIDDEN: &str = "de5eed01-0000-4000-8000-000000000002";
    load_seed(&pool).await;
    let app = TestApp::new(pool.clone());
    let token = admin(&app, &pool).await;

    let res = app
        .patch(&format!("{IDEAS}/{EDITED}"))
        .bearer(&token)
        .json(&json!({
            "name": "Nến thơm admin sửa",
            "gift_type": null,
            "price_min_vnd": 111000,
            "price_max_vnd": 222000,
            "tags": ["quà nhỏ"],
            "occasions": ["christmas"]
        }))
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let res = app
        .post(&format!("{IDEAS}/{HIDDEN}/hide"))
        .bearer(&token)
        .send()
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);

    let before = admin_items(&app, &token).await;
    assert_eq!(item(&before, EDITED)["name"], "Nến thơm admin sửa");
    assert_eq!(item(&before, HIDDEN)["hidden"], true);
    load_seed(&pool).await;
    assert_eq!(admin_items(&app, &token).await, before);
}
