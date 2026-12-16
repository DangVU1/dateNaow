//! "Về người ấy": private partner notes and the partner's birthday (plan 2,
//! Task 4). Only the author ever sees them (spec §6.3, P23).
//!
//! The linked partner is linked through the couples API (`TestApp::link`).

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::partner_notes::infrastructure::delete_all_for_author_in_tx;
use datenaow::modules::users::domain::{Email, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use datenaow::shared::actor::Role;

use crate::common::{TestApp, TestResponse};

const PASSWORD: &str = "correct horse battery";
const NOTES: &str = "/api/v1/partner-notes";
const BIRTHDAY: &str = "/api/v1/partner-notes/birthday";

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

async fn create_note(app: &TestApp, token: &str, body: &str) -> TestResponse {
    app.post(NOTES)
        .bearer(token)
        .json(&json!({ "body": body }))
        .send()
        .await
}

async fn list(app: &TestApp, token: &str) -> TestResponse {
    app.get(NOTES).bearer(token).send().await
}

fn note_path(id: &str) -> String {
    format!("{NOTES}/{id}")
}

fn bodies(res: &TestResponse) -> Vec<String> {
    res.body["notes"]
        .as_array()
        .expect("notes is an array")
        .iter()
        .map(|note| note["body"].as_str().expect("body").to_owned())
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

async fn stored_notes(pool: &PgPool, author_id: Uuid) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM partner_notes WHERE author_id = $1")
        .bind(author_id)
        .fetch_one(pool)
        .await
        .expect("count notes")
}

async fn stored_birthdays(pool: &PgPool, author_id: Uuid) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM partner_birthdays WHERE author_id = $1")
        .bind(author_id)
        .fetch_one(pool)
        .await
        .expect("count birthdays")
}

#[sqlx::test]
async fn owner_creates_lists_updates_and_deletes_notes(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;

    let empty = list(&app, &an).await;
    assert_eq!(empty.status, StatusCode::OK, "{}", empty.text);
    assert_eq!(empty.body, json!({ "birthday": null, "notes": [] }));

    let first = create_note(&app, &an, "  Thích   nến thơm\n\nvà trà sữa  ").await;
    assert_eq!(first.status, StatusCode::CREATED, "{}", first.text);
    assert_eq!(first.body["body"], "Thích nến thơm và trà sữa");
    let first_id = first.body["id"].as_str().expect("id").to_owned();
    assert!(first.body["created_at"].is_string());
    assert!(first.body["updated_at"].is_string());

    let second = create_note(&app, &an, "Ghét đồ cay").await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.text);
    let second_id = second.body["id"].as_str().expect("id").to_owned();

    // Oldest first.
    let listed = list(&app, &an).await;
    assert_eq!(
        bodies(&listed),
        ["Thích nến thơm và trà sữa", "Ghét đồ cay"]
    );

    let updated = app
        .patch(&note_path(&first_id))
        .bearer(&an)
        .json(&json!({ "body": "Thích nến thơm" }))
        .send()
        .await;
    assert_eq!(updated.status, StatusCode::OK, "{}", updated.text);
    assert_eq!(updated.body["id"], first_id.as_str());
    assert_eq!(updated.body["body"], "Thích nến thơm");

    let invalid = app
        .patch(&note_path(&first_id))
        .bearer(&an)
        .json(&json!({ "body": "  \n " }))
        .send()
        .await;
    assert_eq!(
        invalid.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        invalid.text
    );
    assert_eq!(invalid.body["error"]["fields"]["body"], json!(["required"]));

    let too_long = create_note(&app, &an, &"a".repeat(501)).await;
    assert_eq!(too_long.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        too_long.body["error"]["fields"]["body"],
        json!(["too_long"])
    );

    let deleted = app.delete(&note_path(&second_id)).bearer(&an).send().await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT, "{}", deleted.text);
    assert_not_found(&app.delete(&note_path(&second_id)).bearer(&an).send().await);

    assert_eq!(bodies(&list(&app, &an).await), ["Thích nến thơm"]);

    // A malformed id is simply not found.
    assert_not_found(
        &app.delete(&note_path("not-a-uuid"))
            .bearer(&an)
            .send()
            .await,
    );
}

#[sqlx::test]
async fn stranger_and_admin_get_404_for_someone_elses_note(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = token_for(&app, "an@example.com").await;
    let chi = token_for(&app, "chi@example.com").await;
    let admin = admin_token(&app, &pool, "admin@example.com").await;

    let note = create_note(&app, &an, "Bí mật của An: thích hoa hướng dương").await;
    assert_eq!(note.status, StatusCode::CREATED, "{}", note.text);
    let id = note.body["id"].as_str().expect("id").to_owned();

    for token in [&chi, &admin] {
        let patched = app
            .patch(&note_path(&id))
            .bearer(token)
            .json(&json!({ "body": "đã bị sửa" }))
            .send()
            .await;
        assert_not_found(&patched);
        assert_not_found(&app.delete(&note_path(&id)).bearer(token).send().await);

        let listed = list(&app, token).await;
        assert_eq!(listed.status, StatusCode::OK);
        assert_eq!(listed.body["notes"], json!([]));
        assert!(!listed.text.contains("Bí mật"), "{}", listed.text);
    }

    assert_eq!(
        bodies(&list(&app, &an).await),
        ["Bí mật của An: thích hoa hướng dương"]
    );
}

#[sqlx::test]
async fn birthday_set_read_and_clear_only_for_author(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = token_for(&app, "an@example.com").await;
    let chi = token_for(&app, "chi@example.com").await;
    let admin = admin_token(&app, &pool, "admin@example.com").await;

    // Clearing a birthday that was never set is fine.
    let cleared = app.delete(BIRTHDAY).bearer(&an).send().await;
    assert_eq!(cleared.status, StatusCode::NO_CONTENT, "{}", cleared.text);

    let set = app
        .put(BIRTHDAY)
        .bearer(&an)
        .json(&json!({ "day": 29, "month": 11, "year": 1999 }))
        .send()
        .await;
    assert_eq!(set.status, StatusCode::OK, "{}", set.text);
    assert_eq!(set.body, json!({ "day": 29, "month": 11, "year": 1999 }));

    // The static `/birthday` segment is not taken for a note id.
    assert_eq!(
        list(&app, &an).await.body["birthday"],
        json!({ "day": 29, "month": 11, "year": 1999 })
    );

    // Without a year; 29 February is valid then.
    let no_year = app
        .put(BIRTHDAY)
        .bearer(&an)
        .json(&json!({ "day": 29, "month": 2 }))
        .send()
        .await;
    assert_eq!(no_year.status, StatusCode::OK, "{}", no_year.text);
    assert_eq!(no_year.body, json!({ "day": 29, "month": 2, "year": null }));

    // The test clock is 2026-11-25 (Vietnam time): a full date later than
    // today is rejected, and so is 31 April.
    let future = app
        .put(BIRTHDAY)
        .bearer(&an)
        .json(&json!({ "day": 26, "month": 11, "year": 2026 }))
        .send()
        .await;
    assert_eq!(future.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        future.body["error"]["fields"]["year"],
        json!(["year_out_of_range"])
    );
    let invalid = app
        .put(BIRTHDAY)
        .bearer(&an)
        .json(&json!({ "day": 31, "month": 4 }))
        .send()
        .await;
    assert_eq!(invalid.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        invalid.body["error"]["fields"]["date"],
        json!(["invalid_date"])
    );

    // Others never see An's birthday, and clearing theirs leaves An's alone.
    for token in [&chi, &admin] {
        let listed = list(&app, token).await;
        assert_eq!(listed.body["birthday"], Value::Null, "{}", listed.text);
        let cleared = app.delete(BIRTHDAY).bearer(token).send().await;
        assert_eq!(cleared.status, StatusCode::NO_CONTENT);
    }
    assert_eq!(
        list(&app, &an).await.body["birthday"],
        json!({ "day": 29, "month": 2, "year": null })
    );

    let cleared = app.delete(BIRTHDAY).bearer(&an).send().await;
    assert_eq!(cleared.status, StatusCode::NO_CONTENT);
    assert_eq!(list(&app, &an).await.body["birthday"], Value::Null);
}

#[sqlx::test]
async fn responses_never_include_analysis_fields(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;

    // Matches seeded gifts, contexts and a price.
    let created = create_note(&app, &an, "thích nến thơm, không thích son, tầm 300k").await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    assert_eq!(
        keys(&created.body),
        ["body", "created_at", "id", "updated_at"]
    );

    let id = created.body["id"].as_str().expect("id").to_owned();
    let updated = app
        .patch(&note_path(&id))
        .bearer(&an)
        .json(&json!({ "body": "rất mê gấu bông" }))
        .send()
        .await;
    assert_eq!(
        keys(&updated.body),
        ["body", "created_at", "id", "updated_at"]
    );

    let birthday = app
        .put(BIRTHDAY)
        .bearer(&an)
        .json(&json!({ "day": 1, "month": 6 }))
        .send()
        .await;
    assert_eq!(keys(&birthday.body), ["day", "month", "year"]);

    let listed = list(&app, &an).await;
    assert_eq!(keys(&listed.body), ["birthday", "notes"]);
    for note in listed.body["notes"].as_array().expect("notes") {
        assert_eq!(keys(note), ["body", "created_at", "id", "updated_at"]);
    }
    for res in [&created, &updated, &birthday, &listed] {
        for word in ["tags", "liked", "disliked", "price", "intensity", "gift"] {
            assert!(!res.text.contains(word), "{word} in {}", res.text);
        }
    }
}

#[sqlx::test]
async fn note_with_nul_is_saved_without_it(pool: PgPool) {
    // PostgreSQL `TEXT` cannot hold U+0000: it is dropped, not a 500
    // (DECISIONS #59).
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;

    let created = create_note(&app, &an, "Thích\u{0} trà sữa").await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    assert_eq!(created.body["body"], "Thích trà sữa");
    assert_eq!(bodies(&list(&app, &an).await), ["Thích trà sữa"]);
}

#[sqlx::test]
async fn requires_access_token(pool: PgPool) {
    let app = TestApp::new(pool);
    let id = Uuid::from_u128(1).to_string();
    let body = json!({ "body": "x" });
    let requests = [
        app.get(NOTES),
        app.post(NOTES).json(&body),
        app.patch(&note_path(&id)).json(&body),
        app.delete(&note_path(&id)),
        app.put(BIRTHDAY).json(&json!({ "day": 1, "month": 1 })),
        app.delete(BIRTHDAY),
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
    let created = create_note(&app, &an, "Thích mèo").await;
    let id = created.body["id"].as_str().expect("id").to_owned();
    let missing = Uuid::from_u128(1).to_string();

    let responses = [
        created,
        list(&app, &an).await,
        app.get(NOTES).send().await, // 401
        app.patch(&note_path(&id))
            .bearer(&an)
            .json(&json!({ "body": "Thích chó" }))
            .send()
            .await,
        app.delete(&note_path(&missing)).bearer(&an).send().await, // 404
        app.put(BIRTHDAY)
            .bearer(&an)
            .json(&json!({ "day": 1, "month": 1 }))
            .send()
            .await,
        app.put(BIRTHDAY)
            .bearer(&an)
            .json(&json!({ "day": 0, "month": 1 }))
            .send()
            .await, // 422
        app.delete(BIRTHDAY).bearer(&an).send().await,
        app.delete(&note_path(&id)).bearer(&an).send().await,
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
async fn delete_all_for_author_in_tx_rolls_back_with_transaction(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = token_for(&app, "an@example.com").await;
    let chi = token_for(&app, "chi@example.com").await;
    let an_id = user_id(&app, &an).await;
    let chi_id = user_id(&app, &chi).await;
    for token in [&an, &chi] {
        assert_eq!(
            create_note(&app, token, "Thích mèo").await.status,
            StatusCode::CREATED
        );
        assert_eq!(
            create_note(&app, token, "Ghét mưa").await.status,
            StatusCode::CREATED
        );
        let set = app
            .put(BIRTHDAY)
            .bearer(token)
            .json(&json!({ "day": 1, "month": 6 }))
            .send()
            .await;
        assert_eq!(set.status, StatusCode::OK);
    }

    // Rolled back: nothing is deleted.
    let mut tx = pool.begin().await.expect("begin");
    delete_all_for_author_in_tx(&mut tx, an_id)
        .await
        .expect("delete in tx");
    let inside: i64 =
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM partner_notes WHERE author_id = $1")
            .bind(an_id)
            .fetch_one(&mut *tx)
            .await
            .expect("count inside tx");
    assert_eq!(inside, 0);
    tx.rollback().await.expect("rollback");
    assert_eq!(stored_notes(&pool, an_id).await, 2);
    assert_eq!(stored_birthdays(&pool, an_id).await, 1);

    // Committed: only An's notes and birthday are gone.
    let mut tx = pool.begin().await.expect("begin");
    delete_all_for_author_in_tx(&mut tx, an_id)
        .await
        .expect("delete in tx");
    tx.commit().await.expect("commit");
    assert_eq!(stored_notes(&pool, an_id).await, 0);
    assert_eq!(stored_birthdays(&pool, an_id).await, 0);
    assert_eq!(stored_notes(&pool, chi_id).await, 2);
    assert_eq!(stored_birthdays(&pool, chi_id).await, 1);
}

#[sqlx::test(migrations = false)]
async fn openapi_documents_partner_notes(pool: PgPool) {
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    assert_eq!(res.status, StatusCode::OK);
    for (path, method) in [
        (NOTES, "get"),
        (NOTES, "post"),
        ("/api/v1/partner-notes/{id}", "patch"),
        ("/api/v1/partner-notes/{id}", "delete"),
        (BIRTHDAY, "put"),
        (BIRTHDAY, "delete"),
    ] {
        assert!(
            res.body["paths"][path][method].is_object(),
            "missing {method} {path}"
        );
    }
    for schema in [
        "PartnerNotesResponse",
        "PartnerNoteResponse",
        "PartnerBirthdayResponse",
        "PartnerNoteRequest",
        "SetPartnerBirthdayRequest",
    ] {
        assert!(
            res.body["components"]["schemas"][schema].is_object(),
            "{schema} missing"
        );
    }
}

#[sqlx::test]
async fn birthday_numbers_too_large_for_the_columns_are_rejected(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;
    let put = |body: Value| app.put(BIRTHDAY).bearer(&an).json(&body).send();

    let day = put(json!({ "day": 40000, "month": 1 })).await;
    assert_eq!(day.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", day.text);
    assert_eq!(day.body["error"]["fields"]["date"], json!(["invalid_date"]));

    let month = put(json!({ "day": 1, "month": -40000 })).await;
    assert_eq!(month.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        month.body["error"]["fields"]["date"],
        json!(["invalid_date"])
    );

    let year = put(json!({ "day": 1, "month": 1, "year": 40000 })).await;
    assert_eq!(
        year.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        year.text
    );
    assert_eq!(
        year.body["error"]["fields"]["year"],
        json!(["year_out_of_range"])
    );

    // Not an integer at all: the body does not match the schema.
    let huge = put(json!({ "day": 1, "month": 1, "year": 1e30 })).await;
    assert_eq!(huge.status, StatusCode::BAD_REQUEST, "{}", huge.text);
    assert_eq!(huge.body["error"]["code"], "invalid_json");

    assert_eq!(list(&app, &an).await.body["birthday"], Value::Null);
}

#[sqlx::test]
async fn patch_with_a_malformed_id(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;
    let path = note_path("not-a-uuid");

    let valid = app
        .patch(&path)
        .bearer(&an)
        .json(&json!({ "body": "Thích mèo" }))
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
async fn nfd_note_is_stored_as_nfc(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = token_for(&app, "an@example.com").await;
    let nfd = format!("\u{FEFF}{}\u{200B}", "u\u{031B}\u{0303}".repeat(500));

    let created = create_note(&app, &an, &nfd).await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    let nfc = "ữ".repeat(500);
    assert_eq!(created.body["body"], nfc.as_str());

    let stored: String = sqlx::query_scalar::<_, String>("SELECT body FROM partner_notes")
        .fetch_one(&pool)
        .await
        .expect("read body");
    assert_eq!(stored, nfc);
}

#[sqlx::test]
async fn linked_partner_cannot_list_update_or_delete_notes(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = token_for(&app, "an@example.com").await;
    let bo = token_for(&app, "bo@example.com").await;
    let an_id = user_id(&app, &an).await;

    let note = create_note(&app, &an, "Bí mật của An về Bình: thích hoa hướng dương").await;
    assert_eq!(note.status, StatusCode::CREATED, "{}", note.text);
    let id = note.body["id"].as_str().expect("id").to_owned();
    let birthday = app
        .put(BIRTHDAY)
        .bearer(&an)
        .json(&json!({ "day": 29, "month": 11, "year": 1999 }))
        .send()
        .await;
    assert_eq!(birthday.status, StatusCode::OK, "{}", birthday.text);

    app.link(&an, &bo).await;

    let listed = list(&app, &bo).await;
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.text);
    assert_eq!(listed.body["notes"], json!([]));
    assert_eq!(listed.body["birthday"], Value::Null);
    assert!(!listed.text.contains("Bí mật"), "{}", listed.text);

    let patched = app
        .patch(&note_path(&id))
        .bearer(&bo)
        .json(&json!({ "body": "đã bị sửa" }))
        .send()
        .await;
    assert_not_found(&patched);
    assert!(!patched.text.contains("Bí mật"), "{}", patched.text);
    assert_not_found(&app.delete(&note_path(&id)).bearer(&bo).send().await);
    // Bo clearing "their" birthday leaves An's alone.
    let cleared = app.delete(BIRTHDAY).bearer(&bo).send().await;
    assert_eq!(cleared.status, StatusCode::NO_CONTENT);

    // The couple page shows Bo nothing of An's notes either.
    let couple = app.get("/api/v1/couple").bearer(&bo).send().await;
    assert_eq!(couple.body["status"], "linked", "{}", couple.text);
    assert!(!couple.text.contains("Bí mật"), "{}", couple.text);

    assert_eq!(
        bodies(&list(&app, &an).await),
        ["Bí mật của An về Bình: thích hoa hướng dương"]
    );
    assert_eq!(stored_notes(&pool, an_id).await, 1);
    assert_eq!(stored_birthdays(&pool, an_id).await, 1);
}
