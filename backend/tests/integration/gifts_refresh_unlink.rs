//! Occasion state and "already chosen" history (plan 4 Task 5, P58, P62):
//! "refresh notes" deletes the history of the couples the user left and of
//! the user's unlinked time, never the active couple's; unlinking deletes
//! both members' occasion states but keeps the history; the hourly sweep
//! deletes occasion states over 30 days old; and the repository's writes
//! run one after the other for one user and occasion (Review Focus 5, 7).
//!
//! Users, links, unlinks and refreshes go through the API; occasion states
//! and history through `PgGiftOccasionRepository`; raw SQL only seeds date
//! plans and counts rows. The `TestApp` clock starts at
//! 2026-11-25T09:00:00Z (Vietnam day 2026-11-25).

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration as StdDuration;

use axum::http::StatusCode;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use datenaow::modules::couples::infrastructure::refresh_notes_in_tx;
use datenaow::modules::gifts::domain::{
    GiftAnswer, GiftKey, GiftOccasionRepoError, GiftOccasionRepository, OccasionKey, ReminderStage,
};
use datenaow::modules::gifts::infrastructure::{
    PgGiftOccasionRepository, delete_stale_occasions, run_occasion_sweep,
};
use datenaow::shared::clock::Clock;

use crate::common::{TestApp, TestResponse};

const PASSWORD: &str = "correct horse battery";
const COUPLE: &str = "/api/v1/couple";
const REFRESH_ANSWER: &str = "/api/v1/note-prompts/refresh/answer";
/// Rounds of the concurrency test.
const RACE_ROUNDS: usize = 20;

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

async fn unlink(app: &TestApp, user: &User) {
    let res = app.delete(COUPLE).bearer(&user.token).send().await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
}

async fn answer_refresh(app: &TestApp, user: &User) -> TestResponse {
    app.post(REFRESH_ANSWER)
        .bearer(&user.token)
        .json(&json!({ "accept": true }))
        .send()
        .await
}

async fn refresh(app: &TestApp, user: &User) {
    let res = answer_refresh(app, user).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
}

/// The user's active couple.
async fn couple_of(pool: &PgPool, user: &User) -> Uuid {
    sqlx::query_scalar(
        "SELECT couple_id FROM couple_members WHERE user_id = $1 AND left_at IS NULL",
    )
    .bind(user.id)
    .fetch_one(pool)
    .await
    .expect("active couple")
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
}

/// A casual occasion on 2027-01-`day`: a calendar key with no rule to meet.
fn casual(day: u32) -> OccasionKey {
    OccasionKey::casual(date(2027, 1, day))
}

/// Shows `gift` for `key` and chooses it: one `gift_history` row.
async fn choose(
    repo: &PgGiftOccasionRepository,
    giver: &User,
    couple_id: Option<Uuid>,
    key: &OccasionKey,
    gift: &str,
    now: DateTime<Utc>,
) {
    repo.show(giver.id, key, &GiftKey::of_type(gift), false)
        .await
        .expect("show");
    repo.answer(giver.id, key, GiftAnswer::Chosen, couple_id, now)
        .await
        .expect("choose");
}

/// `(giver_id, couple_id)` of every history row, sorted.
async fn history(pool: &PgPool) -> Vec<(Uuid, Option<Uuid>)> {
    sqlx::query_as("SELECT giver_id, couple_id FROM gift_history ORDER BY giver_id, couple_id")
        .fetch_all(pool)
        .await
        .expect("history rows")
}

/// History rows of `giver`, by couple (`None`: unlinked time).
async fn history_of(pool: &PgPool, giver: &User, couple_id: Option<Uuid>) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM gift_history WHERE giver_id = $1 AND couple_id IS NOT DISTINCT FROM $2",
    )
    .bind(giver.id)
    .bind(couple_id)
    .fetch_one(pool)
    .await
    .expect("count history")
}

async fn occasion_rows(pool: &PgPool, user: &User) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM gift_occasions WHERE user_id = $1")
        .bind(user.id)
        .fetch_one(pool)
        .await
        .expect("count occasion rows")
}

async fn occasion_keys(pool: &PgPool) -> BTreeSet<String> {
    sqlx::query_scalar::<_, String>("SELECT occasion_key FROM gift_occasions")
        .fetch_all(pool)
        .await
        .expect("occasion keys")
        .into_iter()
        .collect()
}

/// A surprise plan of `creator`, not tied to a couple, created a week
/// before `starts_at`. Seeded straight in the table.
async fn insert_plan(pool: &PgPool, creator: &User, starts_at: DateTime<Utc>) -> Uuid {
    sqlx::query_scalar(
        r#"INSERT INTO date_plans (creator_id, mode, starts_at, outing_budget_vnd, created_at)
           VALUES ($1, 'surprise', $2, 500000, $3)
           RETURNING id"#,
    )
    .bind(creator.id)
    .bind(starts_at)
    .bind(starts_at - Duration::days(7))
    .fetch_one(pool)
    .await
    .expect("insert plan")
}

#[sqlx::test]
async fn refresh_deletes_own_history_and_the_old_couples_history(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgGiftOccasionRepository::new(pool.clone());
    let now = app.clock.now();
    let an = register(&app, &pool, "an@example.com").await;
    let binh = register(&app, &pool, "binh@example.com").await;
    let chi = register(&app, &pool, "chi@example.com").await;
    let dung = register(&app, &pool, "dung@example.com").await;
    // Before linking: unlinked time of An and of Chi.
    choose(&repo, &an, None, &casual(1), "Nến thơm", now).await;
    choose(&repo, &chi, None, &casual(1), "Son", now).await;
    app.link(&an.token, &binh.token).await;
    app.link(&chi.token, &dung.token).await;
    let old = couple_of(&pool, &an).await;
    let other = couple_of(&pool, &chi).await;
    choose(&repo, &an, Some(old), &casual(2), "Hoa", now).await;
    choose(&repo, &binh, Some(old), &casual(2), "Đồng hồ", now).await;
    choose(&repo, &chi, Some(other), &casual(3), "Sách", now).await;
    choose(&repo, &dung, Some(other), &casual(3), "Gấu bông", now).await;
    unlink(&app, &an).await;

    refresh(&app, &an).await;

    // The old couple's rows of both givers and An's unlinked-time rows are
    // gone; the unrelated couple and Chi's unlinked-time row stay.
    assert_eq!(history_of(&pool, &an, Some(old)).await, 0);
    assert_eq!(history_of(&pool, &binh, Some(old)).await, 0);
    assert_eq!(history_of(&pool, &an, None).await, 0);
    assert_eq!(history_of(&pool, &chi, Some(other)).await, 1);
    assert_eq!(history_of(&pool, &dung, Some(other)).await, 1);
    assert_eq!(history_of(&pool, &chi, None).await, 1);
    assert_eq!(history(&pool).await.len(), 3);
}

#[sqlx::test]
async fn refresh_keeps_history_of_other_couples_of_the_partner(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgGiftOccasionRepository::new(pool.clone());
    let now = app.clock.now();
    let an = register(&app, &pool, "an@example.com").await;
    let binh = register(&app, &pool, "binh@example.com").await;
    let chi = register(&app, &pool, "chi@example.com").await;
    app.link(&an.token, &binh.token).await;
    let old = couple_of(&pool, &an).await;
    choose(&repo, &an, Some(old), &casual(1), "Hoa", now).await;
    choose(&repo, &binh, Some(old), &casual(1), "Son", now).await;
    unlink(&app, &binh).await;
    // Bình's new couple with Chi.
    app.link(&binh.token, &chi.token).await;
    let new = couple_of(&pool, &binh).await;
    choose(&repo, &binh, Some(new), &casual(2), "Nến thơm", now).await;
    choose(&repo, &chi, Some(new), &casual(2), "Sách", now).await;

    refresh(&app, &an).await;

    assert_eq!(history_of(&pool, &an, Some(old)).await, 0);
    assert_eq!(history_of(&pool, &binh, Some(old)).await, 0);
    assert_eq!(history_of(&pool, &binh, Some(new)).await, 1);
    assert_eq!(history_of(&pool, &chi, Some(new)).await, 1);
    assert_eq!(history(&pool).await.len(), 2);
}

#[sqlx::test]
async fn refresh_after_relinking_keeps_the_current_couples_history_and_states(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgGiftOccasionRepository::new(pool.clone());
    let now = app.clock.now();
    let x = register(&app, &pool, "x@example.com").await;
    let b = register(&app, &pool, "b@example.com").await;
    let c = register(&app, &pool, "c@example.com").await;
    app.link(&x.token, &b.token).await;
    let old = couple_of(&pool, &x).await;
    choose(&repo, &x, Some(old), &casual(1), "Hoa", now).await;
    choose(&repo, &b, Some(old), &casual(1), "Son", now).await;
    unlink(&app, &b).await;
    // X links with C while the refresh question is still pending.
    app.link(&x.token, &c.token).await;
    let current = couple_of(&pool, &x).await;
    choose(&repo, &x, Some(current), &casual(2), "Nến thơm", now).await;
    choose(&repo, &c, Some(current), &casual(2), "Sách", now).await;
    repo.set_budget(x.id, &casual(3), Some(300_000))
        .await
        .expect("set budget");
    repo.mark_reminder(x.id, &casual(4), ReminderStage::Early, now)
        .await
        .expect("mark reminder");
    let states_before = occasion_rows(&pool, &x).await;
    assert_eq!(states_before, 3);

    refresh(&app, &x).await;

    assert_eq!(history_of(&pool, &x, Some(old)).await, 0);
    assert_eq!(history_of(&pool, &b, Some(old)).await, 0);
    assert_eq!(history_of(&pool, &x, Some(current)).await, 1);
    assert_eq!(history_of(&pool, &c, Some(current)).await, 1);
    assert_eq!(occasion_rows(&pool, &x).await, states_before);
    let states = repo
        .state(x.id, &[casual(2), casual(3), casual(4)])
        .await
        .expect("state");
    assert_eq!(states.len(), 3);
    let budget = states
        .iter()
        .find(|state| state.key == casual(3))
        .and_then(|state| state.budget_vnd);
    assert_eq!(budget, Some(300_000));
}

#[sqlx::test]
async fn refresh_deletes_own_unlinked_era_history(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgGiftOccasionRepository::new(pool.clone());
    let now = app.clock.now();
    let an = register(&app, &pool, "an@example.com").await;
    let binh = register(&app, &pool, "binh@example.com").await;
    // Before the first link and after unlinking: both unlinked time.
    choose(&repo, &an, None, &casual(1), "Hoa", now).await;
    choose(&repo, &binh, None, &casual(1), "Son", now).await;
    app.link(&an.token, &binh.token).await;
    unlink(&app, &an).await;
    choose(&repo, &an, None, &casual(2), "Nến thơm", now).await;
    choose(&repo, &binh, None, &casual(2), "Sách", now).await;
    assert_eq!(history_of(&pool, &an, None).await, 2);

    refresh(&app, &an).await;

    // Only An's own unlinked-time rows: Bình's are not An's notes.
    assert_eq!(history_of(&pool, &an, None).await, 0);
    assert_eq!(history_of(&pool, &binh, None).await, 2);
}

#[sqlx::test]
async fn refresh_without_pending_prompt_deletes_nothing(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgGiftOccasionRepository::new(pool.clone());
    let now = app.clock.now();
    let an = register(&app, &pool, "an@example.com").await;
    let binh = register(&app, &pool, "binh@example.com").await;
    choose(&repo, &an, None, &casual(1), "Hoa", now).await;
    app.link(&an.token, &binh.token).await;
    let couple = couple_of(&pool, &an).await;
    choose(&repo, &an, Some(couple), &casual(2), "Son", now).await;
    choose(&repo, &binh, Some(couple), &casual(2), "Sách", now).await;
    let before = history(&pool).await;
    assert_eq!(before.len(), 3);

    // Never unlinked: no prompt, so nothing is deleted.
    let res = answer_refresh(&app, &an).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.text);
    let mut tx = pool.begin().await.expect("begin");
    let refreshed = refresh_notes_in_tx(&mut tx, an.id)
        .await
        .expect("refresh in tx");
    tx.commit().await.expect("commit");
    assert!(!refreshed);
    assert_eq!(history(&pool).await, before);

    // After one refresh, a second "yes" finds no prompt and keeps the
    // unlinked-time rows written since.
    unlink(&app, &an).await;
    refresh(&app, &an).await;
    choose(&repo, &an, None, &casual(3), "Nến thơm", now).await;
    let res = answer_refresh(&app, &an).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "{}", res.text);
    assert_eq!(history_of(&pool, &an, None).await, 1);
}

#[sqlx::test]
async fn unlink_deletes_both_members_occasion_states_but_keeps_history(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgGiftOccasionRepository::new(pool.clone());
    let now = app.clock.now();
    let an = register(&app, &pool, "an@example.com").await;
    let binh = register(&app, &pool, "binh@example.com").await;
    let chi = register(&app, &pool, "chi@example.com").await;
    app.link(&an.token, &binh.token).await;
    let couple = couple_of(&pool, &an).await;
    let plan = insert_plan(&pool, &an, now + Duration::days(3)).await;
    choose(&repo, &an, Some(couple), &casual(1), "Hoa", now).await;
    choose(&repo, &binh, Some(couple), &casual(1), "Son", now).await;
    repo.set_budget(an.id, &casual(2), Some(200_000))
        .await
        .expect("set budget");
    repo.record_appearance(an.id, &OccasionKey::plan(plan), 0, date(2026, 11, 25))
        .await
        .expect("record appearance");
    repo.mark_reminder(binh.id, &casual(2), ReminderStage::Late, now)
        .await
        .expect("mark reminder");
    repo.set_budget(chi.id, &casual(2), Some(100_000))
        .await
        .expect("set budget");
    assert_eq!(occasion_rows(&pool, &an).await, 3);
    assert_eq!(occasion_rows(&pool, &binh).await, 2);
    let history_before = history(&pool).await;

    unlink(&app, &binh).await;

    assert_eq!(occasion_rows(&pool, &an).await, 0);
    assert_eq!(occasion_rows(&pool, &binh).await, 0);
    assert_eq!(occasion_rows(&pool, &chi).await, 1);
    assert_eq!(history(&pool).await, history_before);
}

#[sqlx::test]
async fn concurrent_record_appearance_counts_once(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgGiftOccasionRepository::new(pool.clone());
    let now = app.clock.now();
    let today = date(2026, 11, 25);
    let an = register(&app, &pool, "an@example.com").await;

    // A fresh row each round: both calls insert it, one waits for the
    // other's lock, so exactly one shows the cat.
    for round in 0..RACE_ROUNDS {
        let plan = insert_plan(&pool, &an, now + Duration::days(3)).await;
        let key = OccasionKey::plan(plan);
        let (first, second) = tokio::join!(
            repo.record_appearance(an.id, &key, 0, today),
            repo.record_appearance(an.id, &key, 0, today),
        );
        let shown = [first, second]
            .into_iter()
            .map(|result| result.expect("record appearance"))
            .filter(|&shown| shown)
            .count();
        assert_eq!(shown, 1, "round {round}");
    }

    // Once a day, later windows only, never after an answer.
    let plan = insert_plan(&pool, &an, now + Duration::days(3)).await;
    let key = OccasionKey::plan(plan);
    let tomorrow = today + Duration::days(1);
    let record = |index: u8, on: NaiveDate| repo.record_appearance(an.id, &key, index, on);
    assert!(record(0, today).await.expect("window 0"));
    assert!(!record(1, today).await.expect("same day"), "once a day");
    assert!(!record(0, tomorrow).await.expect("window 0 again"));
    assert!(record(1, tomorrow).await.expect("window 1"));
    let state = repo.state(an.id, &[key]).await.expect("state");
    assert_eq!(state.len(), 1);
    assert_eq!(state[0].next_window, 2);
    assert_eq!(state[0].last_appearance_on, Some(tomorrow));
    repo.answer(an.id, &key, GiftAnswer::OwnGift, None, now)
        .await
        .expect("answer");
    assert!(
        !record(2, tomorrow + Duration::days(1))
            .await
            .expect("after answer")
    );
    assert!(record(3, tomorrow).await.is_err(), "only windows 0..=2");
}

#[sqlx::test]
async fn mark_reminder_is_once(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgGiftOccasionRepository::new(pool.clone());
    let now = app.clock.now();
    let an = register(&app, &pool, "an@example.com").await;
    let binh = register(&app, &pool, "binh@example.com").await;
    let key = casual(1);

    assert!(
        repo.mark_reminder(an.id, &key, ReminderStage::Early, now)
            .await
            .expect("first early")
    );
    assert!(
        !repo
            .mark_reminder(an.id, &key, ReminderStage::Early, now)
            .await
            .expect("second early")
    );
    let state = repo.state(an.id, &[key]).await.expect("state");
    assert!(state[0].early_shown && !state[0].late_shown);

    // The late stage is independent of the early one.
    assert!(
        repo.mark_reminder(an.id, &key, ReminderStage::Late, now)
            .await
            .expect("first late")
    );
    assert!(
        !repo
            .mark_reminder(an.id, &key, ReminderStage::Late, now)
            .await
            .expect("second late")
    );
    let state = repo.state(an.id, &[key]).await.expect("state");
    assert!(state[0].early_shown && state[0].late_shown);

    // Another user's state for the same occasion is their own.
    assert!(
        repo.mark_reminder(binh.id, &key, ReminderStage::Early, now)
            .await
            .expect("other user")
    );
    // A key with no row reads as nothing.
    assert!(
        repo.state(an.id, &[casual(9)])
            .await
            .expect("state")
            .is_empty()
    );
}

#[sqlx::test]
async fn plan_occasion_row_rejects_a_budget(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgGiftOccasionRepository::new(pool.clone());
    let now = app.clock.now();
    let an = register(&app, &pool, "an@example.com").await;
    let plan = insert_plan(&pool, &an, now + Duration::days(3)).await;
    let key = OccasionKey::plan(plan);
    repo.show(an.id, &key, &GiftKey::of_type("Hoa"), false)
        .await
        .expect("show");

    // The table refuses it (P58)...
    let error = sqlx::query("UPDATE gift_occasions SET budget_vnd = 1000 WHERE plan_id = $1")
        .bind(plan)
        .execute(&pool)
        .await
        .expect_err("check violation");
    let code = error
        .as_database_error()
        .and_then(|db| db.code())
        .map(|code| code.into_owned());
    assert_eq!(code.as_deref(), Some("23514"), "{error}");

    // ... and so does the repository, without a query.
    let refused = repo.set_budget(an.id, &key, Some(1000)).await;
    assert!(
        matches!(refused, Err(GiftOccasionRepoError::Database(_))),
        "{refused:?}"
    );
    let budget: Option<i64> =
        sqlx::query_scalar("SELECT budget_vnd FROM gift_occasions WHERE plan_id = $1")
            .bind(plan)
            .fetch_one(&pool)
            .await
            .expect("plan row");
    assert_eq!(budget, None);

    // A calendar occasion keeps one, and can clear it.
    repo.set_budget(an.id, &casual(1), Some(500_000))
        .await
        .expect("set budget");
    let state = repo.state(an.id, &[casual(1)]).await.expect("state");
    assert_eq!(state[0].budget_vnd, Some(500_000));
    repo.set_budget(an.id, &casual(1), None)
        .await
        .expect("clear budget");
    let state = repo.state(an.id, &[casual(1)]).await.expect("state");
    assert_eq!(state[0].budget_vnd, None);
}

#[sqlx::test]
async fn chosen_needs_a_current_suggestion_and_writes_history(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgGiftOccasionRepository::new(pool.clone());
    let now = app.clock.now();
    let an = register(&app, &pool, "an@example.com").await;
    let binh = register(&app, &pool, "binh@example.com").await;
    app.link(&an.token, &binh.token).await;
    let couple = couple_of(&pool, &an).await;
    let key = casual(1);

    // Nothing shown yet: nothing to choose, nothing written.
    let refused = repo
        .answer(an.id, &key, GiftAnswer::Chosen, Some(couple), now)
        .await;
    assert!(
        matches!(refused, Err(GiftOccasionRepoError::NoCurrent)),
        "{refused:?}"
    );
    assert!(history(&pool).await.is_empty());
    assert_eq!(occasion_rows(&pool, &an).await, 0);

    // Shown keys are compared as gift keys: one entry per key, any case.
    repo.show(an.id, &key, &GiftKey::of_type("Nến thơm"), false)
        .await
        .expect("show");
    repo.show(an.id, &key, &GiftKey::of_type("Son"), false)
        .await
        .expect("show");
    repo.show(an.id, &key, &GiftKey::of_type("NẾN THƠM"), false)
        .await
        .expect("show again");
    let state = repo.state(an.id, &[key]).await.expect("state");
    assert_eq!(
        state[0].shown_keys,
        [GiftKey::of_type("Nến thơm"), GiftKey::of_type("Son")]
    );
    assert_eq!(state[0].current_key, Some(GiftKey::of_type("nến thơm")));

    repo.answer(an.id, &key, GiftAnswer::Chosen, Some(couple), now)
        .await
        .expect("choose");

    let row: (Uuid, Option<Uuid>, String, String, DateTime<Utc>) = sqlx::query_as(
        "SELECT giver_id, couple_id, gift_key, occasion_key, chosen_at FROM gift_history",
    )
    .fetch_one(&pool)
    .await
    .expect("one history row");
    assert_eq!(row.0, an.id);
    assert_eq!(row.1, Some(couple));
    assert_eq!(
        GiftKey::from_stored(&row.2),
        Some(GiftKey::of_type("Nến thơm"))
    );
    assert_eq!(row.3, key.to_string());
    assert_eq!(row.4, now);
    let state = repo.state(an.id, &[key]).await.expect("state");
    assert_eq!(state[0].answer, Some(GiftAnswer::Chosen));
    assert!(state[0].appearance_state().resolved);

    // Chosen before another occasion of this couple, not this one, not for
    // another couple or the partner.
    let chosen = repo
        .chosen_before(an.id, Some(couple), &casual(2))
        .await
        .expect("chosen before");
    assert_eq!(chosen, BTreeSet::from([GiftKey::of_type("nến thơm")]));
    let same_occasion = repo
        .chosen_before(an.id, Some(couple), &key)
        .await
        .expect("chosen before");
    assert!(same_occasion.is_empty());
    let other_couple = repo
        .chosen_before(an.id, Some(Uuid::from_u128(42)), &casual(2))
        .await
        .expect("chosen before");
    assert!(other_couple.is_empty());
    let unlinked_time = repo
        .chosen_before(an.id, None, &casual(2))
        .await
        .expect("chosen before");
    assert!(unlinked_time.is_empty());
    let partner = repo
        .chosen_before(binh.id, Some(couple), &casual(2))
        .await
        .expect("chosen before");
    assert!(partner.is_empty());

    // Restart starts the shown list again; other answers write no history.
    repo.show(an.id, &casual(2), &GiftKey::of_type("Hoa"), false)
        .await
        .expect("show");
    repo.show(an.id, &casual(2), &GiftKey::of_type("Sách"), true)
        .await
        .expect("restart");
    let state = repo.state(an.id, &[casual(2)]).await.expect("state");
    assert_eq!(state[0].shown_keys, [GiftKey::of_type("Sách")]);
    repo.answer(an.id, &casual(2), GiftAnswer::NoGift, Some(couple), now)
        .await
        .expect("no gift");
    repo.dismiss(an.id, &casual(3), now).await.expect("dismiss");
    let state = repo.state(an.id, &[casual(3)]).await.expect("state");
    assert!(state[0].dismissed);
    assert_eq!(history(&pool).await.len(), 1);
}

#[sqlx::test]
async fn sweep_deletes_occasions_older_than_30_days_only(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgGiftOccasionRepository::new(pool.clone());
    let now = app.clock.now();
    let today = date(2026, 11, 25);
    let an = register(&app, &pool, "an@example.com").await;
    let (repo, an_id) = (&repo, an.id);
    let mark = |key: OccasionKey| async move {
        repo.mark_reminder(an_id, &key, ReminderStage::Early, now)
            .await
            .expect("mark reminder");
        key.to_string()
    };
    let show = |plan: Uuid| async move {
        let key = OccasionKey::plan(plan);
        repo.show(an_id, &key, &GiftKey::of_type("Hoa"), false)
            .await
            .expect("show");
        key.to_string()
    };

    let day_30 = mark(OccasionKey::casual(today - Duration::days(30))).await;
    let day_31 = mark(OccasionKey::casual(today - Duration::days(31))).await;
    let upcoming = mark(OccasionKey::casual(today + Duration::days(5))).await;
    let plan_30 = show(insert_plan(&pool, &an, now - Duration::days(30)).await).await;
    let plan_31 = show(insert_plan(&pool, &an, now - Duration::days(31)).await).await;
    let plan_upcoming = show(insert_plan(&pool, &an, now + Duration::days(3)).await).await;

    let deleted = delete_stale_occasions(&pool, now)
        .await
        .expect("delete stale");

    assert_eq!(deleted, 2);
    let kept = occasion_keys(&pool).await;
    assert!(!kept.contains(&day_31) && !kept.contains(&plan_31));
    assert_eq!(
        kept,
        BTreeSet::from([day_30, upcoming.clone(), plan_30, plan_upcoming.clone()])
    );

    // The loop runs at once, then stops on shutdown.
    app.clock.advance(Duration::days(1));
    let clock: Arc<dyn Clock> = app.clock.clone();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let sweep = tokio::spawn(run_occasion_sweep(
        pool.clone(),
        clock,
        StdDuration::from_secs(3600),
        async move {
            let _ = stopped.await;
        },
    ));
    let deadline = tokio::time::Instant::now() + StdDuration::from_secs(10);
    while occasion_rows(&pool, &an).await > 2 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the first sweep did not run"
        );
        tokio::time::sleep(StdDuration::from_millis(20)).await;
    }
    stop.send(()).expect("sweep still running");
    tokio::time::timeout(StdDuration::from_secs(10), sweep)
        .await
        .expect("sweep stops on shutdown")
        .expect("sweep task does not panic");
    assert_eq!(
        occasion_keys(&pool).await,
        BTreeSet::from([upcoming, plan_upcoming])
    );
}

#[sqlx::test]
async fn a_new_answer_replaces_the_gift_chosen_earlier(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgGiftOccasionRepository::new(pool.clone());
    let now = app.clock.now();
    let an = register(&app, &pool, "an@example.com").await;
    let binh = register(&app, &pool, "binh@example.com").await;
    app.link(&an.token, &binh.token).await;
    let couple = couple_of(&pool, &an).await;
    let key = casual(1);

    // Rows of another giver, another occasion and An's unlinked time (no
    // couple) for this occasion are left alone.
    repo.show(binh.id, &key, &GiftKey::of_type("Sách"), true)
        .await
        .expect("show");
    repo.answer(binh.id, &key, GiftAnswer::Chosen, Some(couple), now)
        .await
        .expect("chosen");
    repo.show(an.id, &casual(2), &GiftKey::of_type("Sách"), true)
        .await
        .expect("show");
    repo.answer(an.id, &casual(2), GiftAnswer::Chosen, Some(couple), now)
        .await
        .expect("chosen");
    repo.show(an.id, &key, &GiftKey::of_type("Nến thơm"), true)
        .await
        .expect("show");
    repo.answer(an.id, &key, GiftAnswer::Chosen, None, now)
        .await
        .expect("chosen while unlinked");
    let others = history(&pool).await.len();
    assert_eq!(others, 3);

    // Chosen twice (a double tap), then another gift: one row, the last.
    repo.show(an.id, &key, &GiftKey::of_type("Hoa"), true)
        .await
        .expect("show");
    for _ in 0..2 {
        repo.answer(an.id, &key, GiftAnswer::Chosen, Some(couple), now)
            .await
            .expect("chosen");
    }
    repo.show(an.id, &key, &GiftKey::of_type("Son"), true)
        .await
        .expect("show");
    repo.answer(an.id, &key, GiftAnswer::Chosen, Some(couple), now)
        .await
        .expect("chosen again");
    assert_eq!(history(&pool).await.len(), others + 1);
    let chosen = repo
        .chosen_before(an.id, Some(couple), &casual(2))
        .await
        .expect("chosen before");
    assert_eq!(chosen, BTreeSet::from([GiftKey::of_type("Son")]));

    // "Mình tự lo quà rồi" afterwards: nothing chosen for that occasion.
    repo.answer(an.id, &key, GiftAnswer::OwnGift, Some(couple), now)
        .await
        .expect("own gift");
    assert_eq!(history(&pool).await.len(), others);
    let unlinked_time = repo
        .chosen_before(an.id, None, &casual(2))
        .await
        .expect("chosen before");
    assert_eq!(
        unlinked_time,
        BTreeSet::from([GiftKey::of_type("Nến thơm")])
    );
}

#[sqlx::test]
async fn show_drops_stored_gift_keys_that_cannot_be_read(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgGiftOccasionRepository::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let key = casual(1);
    // Ten stored entries, one of them unreadable (changed outside the API).
    for n in 0..10 {
        repo.show(an.id, &key, &GiftKey::of_type(&format!("Món {n}")), false)
            .await
            .expect("show");
    }
    sqlx::query(
        "UPDATE gift_occasions SET shown_keys[1] = 'broken' WHERE user_id = $1 AND occasion_key = $2",
    )
    .bind(an.id)
    .bind(key.to_string())
    .execute(&pool)
    .await
    .expect("break one stored key");

    // `state()` counts nine; showing one more keeps ten readable keys.
    let state = repo.state(an.id, &[key]).await.expect("state");
    assert_eq!(state[0].shown_keys.len(), 9);
    repo.show(an.id, &key, &GiftKey::of_type("Món 10"), false)
        .await
        .expect("a tenth readable key fits");
    let state = repo.state(an.id, &[key]).await.expect("state");
    assert_eq!(state[0].shown_keys.len(), 10);
    assert!(!state[0].shown_keys.contains(&GiftKey::of_type("Món 0")));
}

#[sqlx::test]
async fn show_keeps_at_most_ten_gift_keys(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgGiftOccasionRepository::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    let key = casual(1);
    for n in 0..10 {
        repo.show(an.id, &key, &GiftKey::of_type(&format!("Món {n}")), false)
            .await
            .expect("show");
    }
    // Showing a shown gift again is fine; an eleventh gift is refused.
    repo.show(an.id, &key, &GiftKey::of_type("món 3"), false)
        .await
        .expect("show again");
    let eleventh = repo
        .show(an.id, &key, &GiftKey::of_type("Món 10"), false)
        .await;
    assert!(
        matches!(eleventh, Err(GiftOccasionRepoError::Database(_))),
        "{eleventh:?}"
    );
    let state = repo.state(an.id, &[key]).await.expect("state");
    assert_eq!(state[0].shown_keys.len(), 10);
    assert_eq!(state[0].current_key, Some(GiftKey::of_type("Món 3")));
}

#[sqlx::test]
async fn sweep_counts_days_in_vietnam_time(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let repo = PgGiftOccasionRepository::new(pool.clone());
    let an = register(&app, &pool, "an@example.com").await;
    // 18:00 UTC on 25/11 is 01:00 on 26/11 in Vietnam: 26/10 is now 31
    // days back, though only 30 by the UTC date.
    let now = DateTime::parse_from_rfc3339("2026-11-25T18:00:00Z")
        .expect("valid timestamp")
        .with_timezone(&Utc);
    for day in [date(2026, 10, 26), date(2026, 10, 27)] {
        repo.mark_reminder(an.id, &OccasionKey::casual(day), ReminderStage::Early, now)
            .await
            .expect("mark reminder");
    }

    let deleted = delete_stale_occasions(&pool, now)
        .await
        .expect("delete stale");

    assert_eq!(deleted, 1);
    assert_eq!(
        occasion_keys(&pool).await,
        BTreeSet::from([OccasionKey::casual(date(2026, 10, 27)).to_string()])
    );
}
