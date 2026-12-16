//! "Kho mong muốn": the private one-line wish list (plan 2, Task 5). Only the
//! owner ever sees a wish (spec §6.4, P23).
//!
//! The linked partner is linked through the couples API (`TestApp::link`).

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::text_analysis::domain::{KeywordKind, KeywordRepository, NewKeyword};
use datenaow::modules::text_analysis::infrastructure::PgKeywordRepository;
use datenaow::modules::users::domain::{Email, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use datenaow::modules::wishes::application::get_wishes_for_giver::GetWishesForGiverQuery;
use datenaow::modules::wishes::infrastructure::delete_all_for_owner_in_tx;
use datenaow::shared::actor::Role;

use crate::common::{TestApp, TestResponse};

const PASSWORD: &str = "correct horse battery";
const WISHES: &str = "/api/v1/wishes";
const SPEC_EXAMPLE: &str = "Dạo này mệt quá, rất muốn có hộp nến thơm tầm 300k";

/// Registers `email` and returns its access token.
async fn token_for(app: &TestApp, email: &str) -> String {
    let res = app.register(email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["access_token"]
        .as_str()
        .expect("access_token is a string")
        .to_owned()
}

/// Registers `email`, makes it an admin and signs in again so the token
/// carries the admin role.
async fn admin_token(app: &TestApp, pool: &PgPool, email: &str) -> String {
    token_for(app, email).await;
    let changed = PgUserRepository::new(pool.clone())
        .set_role(&Email::parse(email).expect("valid email"), Role::Admin)
        .await
        .expect("set_role runs");
    assert!(changed);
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

async fn user_id(app: &TestApp, token: &str) -> Uuid {
    let res = app.get("/api/v1/me").bearer(token).send().await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res.body["id"]
        .as_str()
        .expect("id is a string")
        .parse()
        .expect("id is a UUID")
}

async fn create_wish(app: &TestApp, token: &str, body: &str) -> TestResponse {
    app.post(WISHES)
        .bearer(token)
        .json(&json!({ "body": body }))
        .send()
        .await
}

async fn list(app: &TestApp, token: &str) -> TestResponse {
    app.get(WISHES).bearer(token).send().await
}

fn wish_path(id: &str) -> String {
    format!("{WISHES}/{id}")
}

fn id_of(res: &TestResponse) -> String {
    res.body["id"].as_str().expect("id").to_owned()
}

fn bodies(res: &TestResponse) -> Vec<String> {
    res.body["wishes"]
        .as_array()
        .expect("wishes is an array")
        .iter()
        .map(|wish| wish["body"].as_str().expect("body").to_owned())
        .collect()
}

fn assert_not_found(res: &TestResponse) {
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.text);
    assert_eq!(res.body["error"]["code"], "not_found", "{}", res.text);
}

fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("JSON object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

async fn stored_wishes(pool: &PgPool, owner_id: Uuid) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM wishes WHERE owner_id = $1")
        .bind(owner_id)
        .fetch_one(pool)
        .await
        .expect("count wishes")
}

#[sqlx::test]
async fn owner_crud_round_trip(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;

    let empty = list(&app, &an).await;
    assert_eq!(empty.status, StatusCode::OK, "{}", empty.text);
    assert_eq!(empty.body, json!({ "wishes": [] }));

    let first = create_wish(&app, &an, "  muốn   nến thơm\n\ntầm 300k  ").await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.text);
    assert_eq!(first.body["body"], "muốn nến thơm tầm 300k");
    assert!(first.body["created_at"].is_string());
    assert!(first.body["updated_at"].is_string());
    let first_id = id_of(&first);

    let second = create_wish(&app, &an, "một chuyến đi Đà Lạt").await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.text);
    let second_id = id_of(&second);

    // Oldest first.
    assert_eq!(
        bodies(&list(&app, &an).await),
        ["muốn nến thơm tầm 300k", "một chuyến đi Đà Lạt"]
    );

    let updated = app
        .patch(&wish_path(&first_id))
        .bearer(&an)
        .json(&json!({ "body": "muốn son tầm 500k" }))
        .send()
        .await;
    assert_eq!(updated.status, StatusCode::OK, "{}", updated.text);
    assert_eq!(updated.body["id"], first_id.as_str());
    assert_eq!(updated.body["body"], "muốn son tầm 500k");

    let blank = app
        .patch(&wish_path(&first_id))
        .bearer(&an)
        .json(&json!({ "body": " \n\t " }))
        .send()
        .await;
    assert_eq!(
        blank.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        blank.text
    );
    assert_eq!(blank.body["error"]["fields"]["body"], json!(["required"]));

    let too_long = create_wish(&app, &an, &"a".repeat(201)).await;
    assert_eq!(too_long.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        too_long.body["error"]["fields"]["body"],
        json!(["too_long"])
    );
    let max = create_wish(&app, &an, &"ữ".repeat(200)).await;
    assert_eq!(max.status, StatusCode::CREATED, "{}", max.text);

    let deleted = app.delete(&wish_path(&second_id)).bearer(&an).send().await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text);
    assert_not_found(&app.delete(&wish_path(&second_id)).bearer(&an).send().await);

    assert_eq!(
        bodies(&list(&app, &an).await),
        ["muốn son tầm 500k".to_owned(), "ữ".repeat(200)]
    );

    // A malformed id is simply not found.
    assert_not_found(
        &app.delete(&wish_path("not-a-uuid"))
            .bearer(&an)
            .send()
            .await,
    );
}

#[sqlx::test]
async fn spec_example_is_saved_verbatim_without_preview(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;

    let created = create_wish(&app, &an, SPEC_EXAMPLE).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    assert_eq!(created.body["body"], SPEC_EXAMPLE);
    assert_eq!(
        keys(&created.body),
        ["body", "created_at", "id", "updated_at"]
    );

    let updated = app
        .patch(&wish_path(&id_of(&created)))
        .bearer(&an)
        .json(&json!({ "body": "rất mê gấu bông, không thích son" }))
        .send()
        .await;
    assert_eq!(updated.status, StatusCode::OK, "{}", updated.text);
    assert_eq!(
        keys(&updated.body),
        ["body", "created_at", "id", "updated_at"]
    );
    create_wish(&app, &an, SPEC_EXAMPLE).await;

    let listed = list(&app, &an).await;
    assert_eq!(keys(&listed.body), ["wishes"]);
    for wish in listed.body["wishes"].as_array().expect("wishes") {
        assert_eq!(keys(wish), ["body", "created_at", "id", "updated_at"]);
    }
    for res in [&created, &updated, &listed] {
        for word in [
            "tags",
            "items",
            "gift",
            "price",
            "very_wanted",
            "intensity",
            "analysis",
        ] {
            assert!(!res.text.contains(word), "{word} in {}", res.text);
        }
    }
}

#[sqlx::test]
async fn stranger_and_admin_get_404_on_someone_elses_wish(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = token_for(&app, "an@example.com").await;
    let chi = token_for(&app, "chi@example.com").await;
    let admin = admin_token(&app, &pool, "admin@example.com").await;

    let wish = create_wish(&app, &an, "Bí mật của An: muốn nến thơm").await;
    assert_eq!(wish.status, StatusCode::CREATED, "{}", wish.text);
    let id = id_of(&wish);

    for token in [&chi, &admin] {
        let patched = app
            .patch(&wish_path(&id))
            .bearer(token)
            .json(&json!({ "body": "đã bị sửa" }))
            .send()
            .await;
        assert_not_found(&patched);
        assert_not_found(&app.delete(&wish_path(&id)).bearer(token).send().await);

        let listed = list(&app, token).await;
        assert_eq!(listed.status, StatusCode::OK);
        assert_eq!(listed.body["wishes"], json!([]));
        assert!(!listed.text.contains("Bí mật"), "{}", listed.text);
    }

    assert_eq!(
        bodies(&list(&app, &an).await),
        ["Bí mật của An: muốn nến thơm"]
    );
}

#[sqlx::test]
async fn analyzed_wishes_use_current_dictionary_after_admin_edit(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = token_for(&app, "an@example.com").await;
    let chi = token_for(&app, "chi@example.com").await;
    // Wishes are read for gift selection only through the linked giver.
    app.link(&an, &chi).await;
    let chi_id = user_id(&app, &chi).await;

    let candle = create_wish(&app, &an, SPEC_EXAMPLE).await;
    let beeswax = create_wish(&app, &an, "muốn nến sáp ong").await;
    let trip = create_wish(&app, &an, "một chuyến đi Đà Lạt").await;
    for res in [&candle, &beeswax, &trip] {
        assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    }
    // Chi's own wishes never show up in An's analysis.
    create_wish(&app, &chi, "rất muốn son").await;

    let analyzed = || {
        app.state
            .wishes
            .for_giver
            .execute(GetWishesForGiverQuery { giver_id: chi_id })
    };
    let id = |res: &TestResponse| id_of(res).parse::<Uuid>().expect("uuid");

    let before = analyzed().await.expect("analyse");
    assert_eq!(
        before.iter().map(|w| w.wish_id).collect::<Vec<_>>(),
        [id(&candle)],
        "only wishes with a known gift"
    );
    let first = &before[0].analysis;
    assert_eq!(first.items[0].gift_name, "Nến thơm");
    assert_eq!(first.price_vnd, Some(300_000));
    assert!(first.very_wanted);

    // What the admin API (Task 9) does: store a keyword, then invalidate.
    let tags = vec!["thư giãn".to_owned()];
    let keyword = NewKeyword::validate(
        KeywordKind::Gift,
        "nến sáp ong",
        Some("Nến sáp ong"),
        &tags,
        None,
    )
    .expect("valid keyword");
    PgKeywordRepository::new(pool)
        .create(keyword)
        .await
        .expect("create keyword");
    app.state.text_analysis.dictionary().invalidate();

    let after = analyzed().await.expect("analyse");
    assert_eq!(
        after.iter().map(|w| w.wish_id).collect::<Vec<_>>(),
        [id(&candle), id(&beeswax)]
    );
    assert_eq!(after[1].analysis.items[0].gift_name, "Nến sáp ong");

    // An edit is analysed again on the next read.
    let edited = app
        .patch(&wish_path(&id_of(&trip)))
        .bearer(&an)
        .json(&json!({ "body": "muốn son" }))
        .send()
        .await;
    assert_eq!(edited.status, StatusCode::OK, "{}", edited.text);
    let edited_ids: Vec<Uuid> = analyzed()
        .await
        .expect("analyse")
        .iter()
        .map(|w| w.wish_id)
        .collect();
    assert_eq!(edited_ids, [id(&candle), id(&beeswax), id(&trip)]);
}

#[sqlx::test]
async fn create_at_100_wishes_is_limit_reached_over_http(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = token_for(&app, "an@example.com").await;
    let chi = token_for(&app, "chi@example.com").await;
    let an_id = user_id(&app, &an).await;
    sqlx::query(
        "INSERT INTO wishes (owner_id, body)
         SELECT $1, 'mong muốn ' || n FROM generate_series(1, 99) AS n",
    )
    .bind(an_id)
    .execute(&pool)
    .await
    .expect("seed 99 wishes");

    let hundredth = create_wish(&app, &an, "mong muốn thứ 100").await;
    assert_eq!(hundredth.status, StatusCode::CREATED, "{}", hundredth.text);

    let over = create_wish(&app, &an, "mong muốn thứ 101").await;
    assert_eq!(over.status, StatusCode::CONFLICT, "{}", over.text);
    assert_eq!(over.body["error"]["code"], "limit_reached");
    assert_eq!(stored_wishes(&pool, an_id).await, 100);

    // The limit is per owner.
    let other = create_wish(&app, &chi, "mong muốn đầu tiên").await;
    assert_eq!(other.status, StatusCode::CREATED, "{}", other.text);
}

#[sqlx::test]
async fn wish_with_nul_is_saved_without_it(pool: PgPool) {
    // PostgreSQL `TEXT` cannot hold U+0000: it is dropped, not a 500
    // (DECISIONS #59).
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;

    let created = create_wish(&app, &an, "muốn nến\u{0} thơm").await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    assert_eq!(created.body["body"], "muốn nến thơm");
    assert_eq!(bodies(&list(&app, &an).await), ["muốn nến thơm"]);
}

#[sqlx::test]
async fn requires_access_token(pool: PgPool) {
    let app = TestApp::new(pool);
    let id = Uuid::from_u128(1).to_string();
    let body = json!({ "body": "x" });
    let requests = [
        app.get(WISHES),
        app.post(WISHES).json(&body),
        app.patch(&wish_path(&id)).json(&body),
        app.delete(&wish_path(&id)),
    ];
    for request in requests {
        let res = request.send().await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{}", res.text);
        assert_eq!(res.body["error"]["code"], "unauthorized");
    }
}

#[sqlx::test]
async fn responses_are_no_store(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;
    let created = create_wish(&app, &an, "muốn son").await;
    let id = id_of(&created);
    let missing = Uuid::from_u128(1).to_string();

    let responses = [
        created,
        list(&app, &an).await,
        app.get(WISHES).send().await,        // 401
        create_wish(&app, &an, "   ").await, // 422
        app.patch(&wish_path(&id))
            .bearer(&an)
            .json(&json!({ "body": "muốn nến thơm" }))
            .send()
            .await,
        app.delete(&wish_path(&missing)).bearer(&an).send().await, // 404
        app.delete(&wish_path(&id)).bearer(&an).send().await,
    ];
    for res in responses {
        assert_eq!(
            res.headers.get("cache-control").map(|v| v.as_bytes()),
            Some(&b"no-store"[..]),
            "status {}: {}",
            res.status,
            res.text
        );
    }
}

#[sqlx::test]
async fn delete_all_for_owner_in_tx_rolls_back_with_transaction(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = token_for(&app, "an@example.com").await;
    let chi = token_for(&app, "chi@example.com").await;
    let an_id = user_id(&app, &an).await;
    let chi_id = user_id(&app, &chi).await;
    for token in [&an, &chi] {
        for body in ["muốn son", "muốn nến thơm"] {
            assert_eq!(
                create_wish(&app, token, body).await.status,
                StatusCode::CREATED
            );
        }
    }

    // Rolled back: nothing is deleted.
    let mut tx = pool.begin().await.expect("begin");
    delete_all_for_owner_in_tx(&mut tx, an_id)
        .await
        .expect("delete in tx");
    let inside: i64 =
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM wishes WHERE owner_id = $1")
            .bind(an_id)
            .fetch_one(&mut *tx)
            .await
            .expect("count inside tx");
    assert_eq!(inside, 0);
    tx.rollback().await.expect("rollback");
    assert_eq!(stored_wishes(&pool, an_id).await, 2);

    // Committed: only An's wishes are gone.
    let mut tx = pool.begin().await.expect("begin");
    delete_all_for_owner_in_tx(&mut tx, an_id)
        .await
        .expect("delete in tx");
    tx.commit().await.expect("commit");
    assert_eq!(stored_wishes(&pool, an_id).await, 0);
    assert_eq!(stored_wishes(&pool, chi_id).await, 2);
}

#[sqlx::test(migrations = false)]
async fn openapi_documents_wishes(pool: PgPool) {
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    assert_eq!(res.status, StatusCode::OK);
    for (path, method) in [
        (WISHES, "get"),
        (WISHES, "post"),
        ("/api/v1/wishes/{id}", "patch"),
        ("/api/v1/wishes/{id}", "delete"),
    ] {
        assert!(
            res.body["paths"][path][method].is_object(),
            "missing {method} {path}"
        );
    }
    for schema in ["WishesResponse", "WishResponse", "WishRequest"] {
        assert!(
            res.body["components"]["schemas"][schema].is_object(),
            "{schema} missing"
        );
    }
}

#[sqlx::test]
async fn patch_with_a_malformed_id(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;
    let path = wish_path("not-a-uuid");

    let valid = app
        .patch(&path)
        .bearer(&an)
        .json(&json!({ "body": "muốn son" }))
        .send()
        .await;
    assert_not_found(&valid);

    // The body is validated before the id is looked up.
    let blank = app
        .patch(&path)
        .bearer(&an)
        .json(&json!({ "body": "   " }))
        .send()
        .await;
    assert_eq!(
        blank.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        blank.text
    );
    assert_eq!(blank.body["error"]["fields"]["body"], json!(["required"]));
}

#[sqlx::test]
async fn nfd_wish_is_stored_as_nfc(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = token_for(&app, "an@example.com").await;
    let nfd = format!("\u{FEFF}{}\u{200B}", "u\u{031B}\u{0303}".repeat(200));

    let created = create_wish(&app, &an, &nfd).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    let nfc = "ữ".repeat(200);
    assert_eq!(created.body["body"], nfc.as_str());

    let stored: String = sqlx::query_scalar::<_, String>("SELECT body FROM wishes")
        .fetch_one(&pool)
        .await
        .expect("read body");
    assert_eq!(stored, nfc);
}

#[sqlx::test]
async fn linked_partner_gets_only_own_wishes_and_404_on_others(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = token_for(&app, "an@example.com").await;
    let bo = token_for(&app, "bo@example.com").await;
    let an_id = user_id(&app, &an).await;

    let an_wish = create_wish(&app, &an, "Bí mật của An: muốn nến thơm").await;
    assert_eq!(an_wish.status, StatusCode::CREATED, "{}", an_wish.text);
    let an_wish_id = id_of(&an_wish);

    app.link(&an, &bo).await;

    let bo_wish = create_wish(&app, &bo, "Bình muốn tai nghe").await;
    assert_eq!(bo_wish.status, StatusCode::CREATED, "{}", bo_wish.text);

    let listed = list(&app, &bo).await;
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.text);
    assert_eq!(bodies(&listed), ["Bình muốn tai nghe"]);
    assert!(!listed.text.contains("Bí mật"), "{}", listed.text);

    let patched = app
        .patch(&wish_path(&an_wish_id))
        .bearer(&bo)
        .json(&json!({ "body": "đã bị sửa" }))
        .send()
        .await;
    assert_not_found(&patched);
    assert!(!patched.text.contains("Bí mật"), "{}", patched.text);
    assert_not_found(&app.delete(&wish_path(&an_wish_id)).bearer(&bo).send().await);

    let couple = app.get("/api/v1/couple").bearer(&bo).send().await;
    assert_eq!(couple.body["status"], "linked", "{}", couple.text);
    assert!(!couple.text.contains("Bí mật"), "{}", couple.text);

    assert_eq!(
        bodies(&list(&app, &an).await),
        ["Bí mật của An: muốn nến thơm"]
    );
    assert_eq!(stored_wishes(&pool, an_id).await, 1);
}
