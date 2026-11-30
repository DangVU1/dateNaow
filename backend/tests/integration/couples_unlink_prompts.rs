//! The cat's note prompts after unlinking and relinking, and "refresh notes"
//! (plan 2, Task 8; P25, P29).

use axum::http::StatusCode;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::couples::infrastructure::refresh_notes_in_tx;

use crate::common::{TestApp, TestResponse};

const PASSWORD: &str = "correct horse battery";
const COUPLE: &str = "/api/v1/couple";
const PROMPTS: &str = "/api/v1/note-prompts";
const NOTES: &str = "/api/v1/partner-notes";
const BIRTHDAY: &str = "/api/v1/partner-notes/birthday";
const WISHES: &str = "/api/v1/wishes";

fn answer_path(kind: &str) -> String {
    format!("{PROMPTS}/{kind}/answer")
}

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

async fn prompts(app: &TestApp, user: &User) -> Value {
    let res = app.get(PROMPTS).bearer(&user.token).send().await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res.body["prompts"].clone()
}

async fn answer(app: &TestApp, user: &User, kind: &str, accept: bool) -> TestResponse {
    app.post(&answer_path(kind))
        .bearer(&user.token)
        .json(&json!({ "accept": accept }))
        .send()
        .await
}

async fn unlink(app: &TestApp, user: &User) {
    let res = app.delete(COUPLE).bearer(&user.token).send().await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
}

/// Gives `user` one partner note, a partner birthday and one wish, all
/// written through the API.
async fn write_private_data(app: &TestApp, user: &User, note: &str, wish: &str) {
    let created = app
        .post(NOTES)
        .bearer(&user.token)
        .json(&json!({ "body": note }))
        .send()
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    let birthday = app
        .put(BIRTHDAY)
        .bearer(&user.token)
        .json(&json!({ "day": 29, "month": 11, "year": 1999 }))
        .send()
        .await;
    assert_eq!(birthday.status, StatusCode::OK, "{}", birthday.text);
    let wished = app
        .post(WISHES)
        .bearer(&user.token)
        .json(&json!({ "body": wish }))
        .send()
        .await;
    assert_eq!(wished.status, StatusCode::CREATED, "{}", wished.text);
}

/// `(notes, birthdays, wishes)` stored for `user`, read from the tables.
async fn stored(pool: &PgPool, user: &User) -> (i64, i64, i64) {
    let count = |sql: &'static str| async move {
        sqlx::query_scalar::<_, i64>(sql)
            .bind(user.id)
            .fetch_one(pool)
            .await
            .expect("count rows")
    };
    (
        count("SELECT count(*) FROM partner_notes WHERE author_id = $1").await,
        count("SELECT count(*) FROM partner_birthdays WHERE author_id = $1").await,
        count("SELECT count(*) FROM wishes WHERE owner_id = $1").await,
    )
}

/// What `user` sees through the API: the notes page and the wish list.
async fn visible(app: &TestApp, user: &User) -> (Value, Value) {
    let notes = app.get(NOTES).bearer(&user.token).send().await;
    assert_eq!(notes.status, StatusCode::OK, "{}", notes.text);
    let wishes = app.get(WISHES).bearer(&user.token).send().await;
    assert_eq!(wishes.status, StatusCode::OK, "{}", wishes.text);
    (notes.body, wishes.body)
}

fn assert_error(res: &TestResponse, status: StatusCode, code: &str) {
    assert_eq!(res.status, status, "{}", res.text);
    assert_eq!(res.body["error"]["code"], code, "{}", res.text);
}

#[sqlx::test]
async fn unlink_gives_both_users_a_refresh_prompt(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let bo = register(&app, &pool, "bo@example.com").await;
    app.link(&an.token, &bo.token).await;
    assert_eq!(prompts(&app, &an).await, json!([]));
    assert_eq!(prompts(&app, &bo).await, json!([]));

    // An unlinks; Bo is offline and sees the question the next time.
    unlink(&app, &an).await;

    assert_eq!(prompts(&app, &an).await, json!(["refresh"]));
    assert_eq!(prompts(&app, &bo).await, json!(["refresh"]));
}

#[sqlx::test]
async fn refresh_accept_wipes_own_notes_birthday_and_wishes_but_not_the_ex_partners(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let bo = register(&app, &pool, "bo@example.com").await;
    app.link(&an.token, &bo.token).await;
    write_private_data(&app, &an, "Bo thích trà sữa", "muốn nến thơm").await;
    write_private_data(&app, &bo, "An thích hoa hồng", "muốn đi Đà Lạt").await;
    unlink(&app, &an).await;
    let bo_before = visible(&app, &bo).await;

    let res = answer(&app, &an, "refresh", true).await;

    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    assert_eq!(stored(&pool, &an).await, (0, 0, 0));
    let (notes, wishes) = visible(&app, &an).await;
    assert_eq!(notes, json!({ "birthday": null, "notes": [] }));
    assert_eq!(wishes, json!({ "wishes": [] }));
    assert_eq!(prompts(&app, &an).await, json!([]));
    // Bo's data and Bo's own question are untouched.
    assert_eq!(stored(&pool, &bo).await, (1, 1, 1));
    assert_eq!(visible(&app, &bo).await, bo_before);
    assert_eq!(prompts(&app, &bo).await, json!(["refresh"]));
    // Answered once: a second "yes" finds nothing to answer.
    assert_error(
        &answer(&app, &an, "refresh", true).await,
        StatusCode::NOT_FOUND,
        "not_found",
    );
}

#[sqlx::test]
async fn refresh_decline_keeps_everything(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let bo = register(&app, &pool, "bo@example.com").await;
    app.link(&an.token, &bo.token).await;
    write_private_data(&app, &an, "Bo thích trà sữa", "muốn nến thơm").await;
    unlink(&app, &an).await;
    let before = visible(&app, &an).await;

    let res = answer(&app, &an, "refresh", false).await;

    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    assert_eq!(stored(&pool, &an).await, (1, 1, 1));
    assert_eq!(visible(&app, &an).await, before);
    assert_eq!(prompts(&app, &an).await, json!([]));
    // Declined is answered: a later "yes" cannot wipe anything.
    assert_error(
        &answer(&app, &an, "refresh", true).await,
        StatusCode::NOT_FOUND,
        "not_found",
    );
    assert_eq!(stored(&pool, &an).await, (1, 1, 1));
}

#[sqlx::test]
async fn never_linked_user_has_no_prompts(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    write_private_data(&app, &an, "Người ấy thích trà sữa", "muốn nến thơm").await;

    let res = app.get(PROMPTS).bearer(&an.token).send().await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body, json!({ "prompts": [] }));

    // Nobody asked, so no answer can delete anything.
    for (kind, accept) in [
        ("refresh", true),
        ("refresh", false),
        ("update", true),
        ("update", false),
    ] {
        assert_error(
            &answer(&app, &an, kind, accept).await,
            StatusCode::NOT_FOUND,
            "not_found",
        );
    }
    assert_eq!(stored(&pool, &an).await, (1, 1, 1));
}

#[sqlx::test]
async fn first_link_asks_nothing_relink_asks_update(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let bo = register(&app, &pool, "bo@example.com").await;
    let chi = register(&app, &pool, "chi@example.com").await;
    app.link(&an.token, &bo.token).await;
    assert_eq!(prompts(&app, &an).await, json!([]));
    assert_eq!(prompts(&app, &bo).await, json!([]));
    write_private_data(&app, &an, "Bo thích trà sữa", "muốn nến thơm").await;
    unlink(&app, &an).await;
    let declined = answer(&app, &an, "refresh", false).await;
    assert_eq!(declined.status, StatusCode::NO_CONTENT, "{}", declined.text);

    // An was linked before, Chi never was.
    app.link(&chi.token, &an.token).await;

    assert_eq!(prompts(&app, &an).await, json!(["update"]));
    assert_eq!(prompts(&app, &chi).await, json!([]));
    // "Yes" to update only clears the question; the frontend opens the
    // notes page.
    let res = answer(&app, &an, "update", true).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    assert_eq!(prompts(&app, &an).await, json!([]));
    assert_eq!(stored(&pool, &an).await, (1, 1, 1));
}

#[sqlx::test]
async fn refresh_still_pending_after_relinking_and_listed_first(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let bo = register(&app, &pool, "bo@example.com").await;
    let chi = register(&app, &pool, "chi@example.com").await;
    app.link(&an.token, &bo.token).await;
    unlink(&app, &bo).await;

    // An links with Chi without answering the refresh question.
    app.link(&an.token, &chi.token).await;

    assert_eq!(prompts(&app, &an).await, json!(["refresh", "update"]));
    assert_eq!(prompts(&app, &chi).await, json!([]));
    assert_eq!(prompts(&app, &bo).await, json!(["refresh"]));
}

#[sqlx::test]
async fn refresh_is_atomic_when_a_delete_fails(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let bo = register(&app, &pool, "bo@example.com").await;
    app.link(&an.token, &bo.token).await;
    write_private_data(&app, &an, "Bo thích trà sữa", "muốn nến thơm").await;
    unlink(&app, &an).await;

    // Rolled back after every delete ran: nothing is gone.
    let mut tx = pool.begin().await.expect("begin");
    let refreshed = refresh_notes_in_tx(&mut tx, an.id)
        .await
        .expect("refresh in tx");
    assert!(refreshed);
    tx.rollback().await.expect("rollback");
    assert_eq!(stored(&pool, &an).await, (1, 1, 1));
    assert_eq!(prompts(&app, &an).await, json!(["refresh"]));

    // The last delete (wishes) fails after the prompt, the notes and the
    // birthday were deleted: the whole answer is undone.
    sqlx::raw_sql(
        r#"CREATE FUNCTION test_fail_delete() RETURNS trigger LANGUAGE plpgsql AS $$
           BEGIN RAISE EXCEPTION 'forced failure'; END $$;
           CREATE TRIGGER test_fail_wish_delete BEFORE DELETE ON wishes
           FOR EACH STATEMENT EXECUTE FUNCTION test_fail_delete();"#,
    )
    .execute(&pool)
    .await
    .expect("install failing trigger");

    let failed = answer(&app, &an, "refresh", true).await;

    assert_error(&failed, StatusCode::INTERNAL_SERVER_ERROR, "internal_error");
    assert_eq!(stored(&pool, &an).await, (1, 1, 1));
    assert_eq!(prompts(&app, &an).await, json!(["refresh"]));

    // Once the failure is gone the same answer goes through.
    sqlx::raw_sql("DROP TRIGGER test_fail_wish_delete ON wishes")
        .execute(&pool)
        .await
        .expect("drop trigger");
    let res = answer(&app, &an, "refresh", true).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    assert_eq!(stored(&pool, &an).await, (0, 0, 0));
}

#[sqlx::test]
async fn unrecognized_entries_survive_refresh(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let bo = register(&app, &pool, "bo@example.com").await;
    app.link(&an.token, &bo.token).await;
    write_private_data(&app, &an, "Bo mê quokka xyzabc", "muốn zorblat qwerty").await;
    let count_entries = || async {
        sqlx::query_scalar::<_, i64>(
            "SELECT (SELECT count(*) FROM unrecognized_keywords)
                  + (SELECT count(*) FROM unrecognized_keyword_users)",
        )
        .fetch_one(&pool)
        .await
        .expect("count unrecognized entries")
    };
    let before = count_entries().await;
    assert!(before > 0, "the test lines must leave unrecognised phrases");
    unlink(&app, &an).await;

    let res = answer(&app, &an, "refresh", true).await;

    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    assert_eq!(stored(&pool, &an).await, (0, 0, 0));
    // Not tied to a user, so a user's refresh does not remove them (P15).
    assert_eq!(count_entries().await, before);
}

#[sqlx::test]
async fn concurrent_refresh_accepts_wipe_once(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let bo = register(&app, &pool, "bo@example.com").await;
    app.link(&an.token, &bo.token).await;
    write_private_data(&app, &an, "Bo thích trà sữa", "muốn nến thơm").await;
    unlink(&app, &an).await;

    // A double tap sends the same "yes" twice at once.
    let (first, second) = tokio::join!(
        answer(&app, &an, "refresh", true),
        answer(&app, &an, "refresh", true),
    );

    let mut statuses = [first.status, second.status];
    statuses.sort();
    assert_eq!(
        statuses,
        [StatusCode::NO_CONTENT, StatusCode::NOT_FOUND],
        "{} / {}",
        first.text,
        second.text
    );
    assert_eq!(stored(&pool, &an).await, (0, 0, 0));
}

#[sqlx::test]
async fn unknown_kind_is_not_found_and_deletes_nothing(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let bo = register(&app, &pool, "bo@example.com").await;
    app.link(&an.token, &bo.token).await;
    write_private_data(&app, &an, "Bo thích trà sữa", "muốn nến thơm").await;
    unlink(&app, &an).await;

    for kind in ["bogus", "Refresh", "REFRESH", "refresh%20", "%20refresh"] {
        assert_error(
            &answer(&app, &an, kind, true).await,
            StatusCode::NOT_FOUND,
            "not_found",
        );
    }
    assert_eq!(stored(&pool, &an).await, (1, 1, 1));
    assert_eq!(prompts(&app, &an).await, json!(["refresh"]));
}

#[sqlx::test]
async fn unknown_kind_is_not_found_even_with_an_invalid_body(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let path = answer_path("bogus");

    let bad_bodies = [
        app.post(&path)
            .bearer(&an.token)
            .json(&json!({}))
            .send()
            .await,
        app.post(&path)
            .bearer(&an.token)
            .json(&json!({ "accept": "yes" }))
            .send()
            .await,
        app.post(&path)
            .bearer(&an.token)
            .body("not json")
            .header("content-type", "application/json")
            .send()
            .await,
        app.post(&path).bearer(&an.token).send().await,
    ];
    for res in &bad_bodies {
        assert_error(res, StatusCode::NOT_FOUND, "not_found");
    }
}

#[sqlx::test]
async fn answer_body_must_be_a_boolean_accept(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let bo = register(&app, &pool, "bo@example.com").await;
    app.link(&an.token, &bo.token).await;
    write_private_data(&app, &an, "Bo thích trà sữa", "muốn nến thơm").await;
    unlink(&app, &an).await;

    for body in [
        json!({}),
        json!({ "accept": "true" }),
        json!({ "accept": 1 }),
        json!({ "accept": true, "user_id": bo.id }),
    ] {
        let res = app
            .post(&answer_path("refresh"))
            .bearer(&an.token)
            .json(&body)
            .send()
            .await;
        assert_error(&res, StatusCode::BAD_REQUEST, "invalid_json");
    }
    assert_eq!(stored(&pool, &an).await, (1, 1, 1));
    assert_eq!(prompts(&app, &an).await, json!(["refresh"]));
}

#[sqlx::test]
async fn note_prompt_routes_require_token_and_are_no_store(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let accept = json!({ "accept": true });
    let refresh = answer_path("refresh");

    let anonymous = [
        app.get(PROMPTS).send().await,
        app.post(&refresh).json(&accept).send().await,
        app.get(PROMPTS).bearer("not-a-jwt").send().await,
    ];
    for res in &anonymous {
        assert_error(res, StatusCode::UNAUTHORIZED, "unauthorized");
    }

    let signed_in = [
        app.get(PROMPTS).bearer(&an.token).send().await, // 200
        app.post(&refresh)
            .bearer(&an.token)
            .json(&accept)
            .send()
            .await, // 404
        app.post(&answer_path("bogus"))
            .bearer(&an.token)
            .json(&accept)
            .send()
            .await, // 404
    ];
    for res in anonymous.iter().chain(signed_in.iter()) {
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
async fn openapi_documents_note_prompts(pool: PgPool) {
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(res.body["paths"][PROMPTS]["get"].is_object());
    assert!(res.body["paths"]["/api/v1/note-prompts/{kind}/answer"]["post"].is_object());
    for schema in ["NotePromptsResponse", "AnswerNotePromptRequest"] {
        assert!(
            res.body["components"]["schemas"][schema].is_object(),
            "missing schema {schema}"
        );
    }
}
