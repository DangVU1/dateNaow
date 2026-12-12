//! Couples: invite codes, linking and unlinking. The first part tests the
//! repository (plan 2, Task 6), the second the API (Task 7).

use std::time::Duration as StdDuration;

use axum::http::StatusCode;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use datenaow::modules::couples::domain::{
    CoupleRepoError, CoupleRepository, InviteCode, NotePromptKind, RedeemError,
};
use datenaow::modules::couples::infrastructure::PgCoupleRepository;
use datenaow::modules::users::domain::{Email, NewUser, UserRepository};
use datenaow::modules::users::infrastructure::PgUserRepository;
use serde_json::{Value, json};

use crate::common::{TestApp, TestRequest, TestResponse};

const LOCK_WAIT_TIMEOUT: StdDuration = StdDuration::from_secs(10);

fn t0() -> DateTime<Utc> {
    "2026-11-25T09:00:00Z".parse().expect("valid timestamp")
}

fn day() -> Duration {
    Duration::hours(24)
}

fn code(raw: &str) -> InviteCode {
    InviteCode::from_stored(raw).expect("valid test code")
}

async fn user(pool: &PgPool, email: &str) -> Uuid {
    PgUserRepository::new(pool.clone())
        .create(NewUser {
            email: Email::parse(email).expect("valid email"),
            password_hash: "hash".to_owned(),
        })
        .await
        .expect("create user")
        .id
}

/// `user_id` opens an invite with `raw` at `t0()`, valid for 24 hours.
async fn invite(repo: &PgCoupleRepository, user_id: Uuid, raw: &str) -> InviteCode {
    let code = code(raw);
    repo.replace_invite(user_id, &code, t0(), t0() + day())
        .await
        .expect("replace_invite");
    code
}

/// Links `inviter` and `redeemer` through a new invite with `raw`.
async fn link(repo: &PgCoupleRepository, inviter: Uuid, redeemer: Uuid, raw: &str) {
    let code = invite(repo, inviter, raw).await;
    repo.redeem(&code, redeemer, t0())
        .await
        .expect("redeem links the two users");
}

async fn prompts(repo: &PgCoupleRepository, user_id: Uuid) -> Vec<NotePromptKind> {
    repo.list_prompts(user_id).await.expect("list_prompts")
}

/// Waits until at least `n` other backends of this test database wait on a
/// lock. Polls `pg_stat_activity` instead of sleeping blindly.
async fn wait_for_lock_waiters(pool: &PgPool, n: i64) {
    let deadline = tokio::time::Instant::now() + LOCK_WAIT_TIMEOUT;
    loop {
        let waiting = sqlx::query_scalar::<_, i64>(
            r#"SELECT count(*) FROM pg_stat_activity
               WHERE datname = current_database()
                 AND pid <> pg_backend_pid()
                 AND wait_event_type = 'Lock'"#,
        )
        .fetch_one(pool)
        .await
        .expect("read pg_stat_activity");
        if waiting >= n {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "expected {n} backends waiting on a lock, saw {waiting}"
        );
        tokio::time::sleep(StdDuration::from_millis(10)).await;
    }
}

/// Inserts a couple of `user_id` with nobody else, without committing.
async fn uncommitted_membership(pool: &PgPool, user_id: Uuid) -> Transaction<'static, Postgres> {
    let mut tx = pool.begin().await.expect("begin");
    let couple_id =
        sqlx::query_scalar::<_, Uuid>("INSERT INTO couples (linked_at) VALUES ($1) RETURNING id")
            .bind(t0())
            .fetch_one(&mut *tx)
            .await
            .expect("insert couple");
    sqlx::query("INSERT INTO couple_members (couple_id, user_id) VALUES ($1, $2)")
        .bind(couple_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .expect("insert member");
    tx
}

async fn couple_count(pool: &PgPool) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT count(*) FROM couples")
        .fetch_one(pool)
        .await
        .expect("count couples")
}

#[sqlx::test]
async fn replace_invite_revokes_previous_open_invite(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;

    let first = invite(&repo, an, "MEO-7K3QXD").await;
    let later = t0() + Duration::minutes(5);
    let second = code("MEO-8M4RYE");
    let opened = repo
        .replace_invite(an, &second, later, later + day())
        .await
        .expect("replace_invite");
    assert_eq!(opened.code, second);
    assert_eq!(opened.expires_at, later + day());

    let open = repo.open_invite(an, later).await.expect("open_invite");
    assert_eq!(open, Some(opened));
    let revoked = sqlx::query_scalar::<_, Option<DateTime<Utc>>>(
        "SELECT revoked_at FROM couple_invites WHERE code = $1",
    )
    .bind(first.as_str())
    .fetch_one(&pool)
    .await
    .expect("read first invite");
    assert_eq!(revoked, Some(later));

    let err = repo.redeem(&first, bo, later).await.unwrap_err();
    assert!(matches!(err, RedeemError::InvalidOrExpired), "{err:?}");
}

#[sqlx::test]
async fn replace_invite_with_an_existing_code_is_code_collision(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    let taken = invite(&repo, an, "MEO-7K3QXD").await;
    let bo_code = invite(&repo, bo, "MEO-8M4RYE").await;

    let err = repo
        .replace_invite(bo, &taken, t0(), t0() + day())
        .await
        .unwrap_err();
    assert!(matches!(err, CoupleRepoError::CodeCollision), "{err:?}");
    // The failed attempt was rolled back: An's code and Bình's earlier code
    // are both still open.
    let open = repo.open_invite(an, t0()).await.expect("open_invite");
    assert_eq!(open.map(|i| i.code), Some(taken));
    let open = repo.open_invite(bo, t0()).await.expect("open_invite");
    assert_eq!(open.map(|i| i.code), Some(bo_code));
}

#[sqlx::test]
async fn replace_invite_while_a_redeem_links_the_user_is_already_linked(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    let an_code = invite(&repo, an, "MEO-7K3QXD").await;

    // Hold An's invite row: the redeem takes both user locks, then waits here.
    let mut gate = pool.begin().await.expect("begin gate");
    sqlx::query("SELECT 1 FROM couple_invites WHERE code = $1 FOR UPDATE")
        .bind(an_code.as_str())
        .execute(&mut *gate)
        .await
        .expect("lock invite");
    let redeem = {
        let repo = repo.clone();
        tokio::spawn(async move { repo.redeem(&an_code, bo, t0()).await })
    };
    wait_for_lock_waiters(&pool, 1).await;
    // An asks for a new code while the redeem is in flight: it waits on An's
    // user row, which the redeem holds.
    let replace = {
        let repo = repo.clone();
        let new_code = code("MEO-8M4RYE");
        tokio::spawn(async move { repo.replace_invite(an, &new_code, t0(), t0() + day()).await })
    };
    wait_for_lock_waiters(&pool, 2).await;
    gate.commit().await.expect("release gate");

    redeem
        .await
        .expect("task runs")
        .expect("redeem links An and Bình");
    let err = replace.await.expect("task runs").unwrap_err();
    assert!(matches!(err, CoupleRepoError::AlreadyLinked), "{err:?}");
    assert_eq!(repo.open_invite(an, t0()).await.expect("open_invite"), None);
}

#[sqlx::test]
async fn replace_invite_when_linked_is_already_linked(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    link(&repo, an, bo, "MEO-7K3QXD").await;

    let err = repo
        .replace_invite(bo, &code("MEO-8M4RYE"), t0(), t0() + day())
        .await
        .unwrap_err();
    assert!(matches!(err, CoupleRepoError::AlreadyLinked), "{err:?}");
    assert_eq!(repo.open_invite(bo, t0()).await.expect("open_invite"), None);
}

#[sqlx::test]
async fn concurrent_replace_invite_maps_to_concurrent_replace_not_500(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;

    // Another request has inserted An's open invite but not committed yet.
    let mut other = pool.begin().await.expect("begin");
    sqlx::query(
        r#"INSERT INTO couple_invites (inviter_id, code, created_at, expires_at)
           VALUES ($1, 'MEO-7K3QXD', $2, $3)"#,
    )
    .bind(an)
    .bind(t0())
    .bind(t0() + day())
    .execute(&mut *other)
    .await
    .expect("insert concurrent invite");

    let racer = {
        let repo = repo.clone();
        tokio::spawn(async move {
            repo.replace_invite(an, &code("MEO-8M4RYE"), t0(), t0() + day())
                .await
        })
    };
    // The racer's INSERT waits on the open-invite unique index.
    wait_for_lock_waiters(&pool, 1).await;
    other.commit().await.expect("commit concurrent invite");

    let err = racer.await.expect("task runs").unwrap_err();
    assert!(matches!(err, CoupleRepoError::ConcurrentReplace), "{err:?}");
    let open = repo.open_invite(an, t0()).await.expect("open_invite");
    assert_eq!(open.map(|i| i.code), Some(code("MEO-7K3QXD")));
}

#[sqlx::test]
async fn redeem_creates_couple_visible_to_both(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    let code = invite(&repo, an, "MEO-7K3QXD").await;
    let now = t0() + Duration::hours(1);

    let seen_by_bo = repo.redeem(&code, bo, now).await.expect("redeem");
    assert_eq!(seen_by_bo.partner_id, an);
    assert_eq!(seen_by_bo.partner_email.as_str(), "an@example.com");
    assert_eq!(seen_by_bo.linked_at, now);
    assert_eq!(seen_by_bo.anniversary_on, None);
    assert_eq!(
        repo.active_couple(bo).await.expect("active_couple"),
        Some(seen_by_bo.clone())
    );

    let seen_by_an = repo
        .active_couple(an)
        .await
        .expect("active_couple")
        .expect("An is linked");
    assert_eq!(seen_by_an.couple_id, seen_by_bo.couple_id);
    assert_eq!(seen_by_an.partner_id, bo);
    assert_eq!(seen_by_an.partner_email.as_str(), "bo@example.com");
    assert_eq!(seen_by_an.linked_at, now);

    assert_eq!(
        repo.partner_of(an).await.expect("partner_of"),
        Some((seen_by_bo.couple_id, bo))
    );
    assert_eq!(
        repo.partner_of(bo).await.expect("partner_of"),
        Some((seen_by_bo.couple_id, an))
    );
    // The code is used up, and a first link asks nothing (P25).
    assert_eq!(repo.open_invite(an, now).await.expect("open_invite"), None);
    assert!(prompts(&repo, an).await.is_empty());
    assert!(prompts(&repo, bo).await.is_empty());
}

#[sqlx::test]
async fn redeem_twice_is_invalid_or_expired(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    let chi = user(&pool, "chi@example.com").await;
    let code = invite(&repo, an, "MEO-7K3QXD").await;
    repo.redeem(&code, bo, t0()).await.expect("first redeem");

    for redeemer in [chi, bo] {
        let err = repo.redeem(&code, redeemer, t0()).await.unwrap_err();
        assert!(matches!(err, RedeemError::InvalidOrExpired), "{err:?}");
    }
    assert_eq!(repo.active_couple(chi).await.expect("active_couple"), None);
    assert_eq!(couple_count(&pool).await, 1);
}

#[sqlx::test]
async fn redeem_of_unknown_code_is_invalid_or_expired(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let bo = user(&pool, "bo@example.com").await;
    let err = repo
        .redeem(&code("MEO-7K3QXD"), bo, t0())
        .await
        .unwrap_err();
    assert!(matches!(err, RedeemError::InvalidOrExpired), "{err:?}");
}

#[sqlx::test]
async fn redeem_after_24h_is_invalid_or_expired(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    let code = invite(&repo, an, "MEO-7K3QXD").await;
    let expires_at = t0() + day();

    assert_eq!(
        repo.open_invite(an, expires_at).await.expect("open_invite"),
        None
    );
    let err = repo.redeem(&code, bo, expires_at).await.unwrap_err();
    assert!(matches!(err, RedeemError::InvalidOrExpired), "{err:?}");

    // One second earlier the code still works.
    repo.redeem(&code, bo, expires_at - Duration::seconds(1))
        .await
        .expect("redeem just before expiry");
}

#[sqlx::test]
async fn redeem_own_code_is_own_code(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let code = invite(&repo, an, "MEO-7K3QXD").await;

    let err = repo.redeem(&code, an, t0()).await.unwrap_err();
    assert!(matches!(err, RedeemError::OwnCode), "{err:?}");
    assert_eq!(repo.active_couple(an).await.expect("active_couple"), None);
    let open = repo.open_invite(an, t0()).await.expect("open_invite");
    assert_eq!(open.map(|i| i.code), Some(code));
}

#[sqlx::test]
async fn redeem_when_redeemer_already_linked_is_already_linked(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    let chi = user(&pool, "chi@example.com").await;
    link(&repo, chi, bo, "MEO-9N5SZF").await;
    let code = invite(&repo, an, "MEO-7K3QXD").await;

    let err = repo.redeem(&code, bo, t0()).await.unwrap_err();
    assert!(matches!(err, RedeemError::AlreadyLinked), "{err:?}");
    // Nothing changed: Bình stays with Chi and An's code stays open.
    let bo_couple = repo.partner_of(bo).await.expect("partner_of");
    assert_eq!(bo_couple.map(|(_, partner)| partner), Some(chi));
    let open = repo.open_invite(an, t0()).await.expect("open_invite");
    assert_eq!(open.map(|i| i.code), Some(code));
}

#[sqlx::test]
async fn redeem_maps_a_concurrent_membership_to_already_linked(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    let code = invite(&repo, an, "MEO-7K3QXD").await;

    // Bình's membership is being written by another transaction, so the
    // redeem's own check does not see it; only the unique index does.
    let other = uncommitted_membership(&pool, bo).await;
    let racer = {
        let repo = repo.clone();
        let code = code.clone();
        tokio::spawn(async move { repo.redeem(&code, bo, t0()).await })
    };
    wait_for_lock_waiters(&pool, 1).await;
    other.commit().await.expect("commit concurrent membership");

    let err = racer.await.expect("task runs").unwrap_err();
    assert!(matches!(err, RedeemError::AlreadyLinked), "{err:?}");
    assert_eq!(repo.active_couple(an).await.expect("active_couple"), None);
    let open = repo.open_invite(an, t0()).await.expect("open_invite");
    assert_eq!(open.map(|i| i.code), Some(code));
}

#[sqlx::test]
async fn redeem_when_inviter_already_linked_is_invalid_or_expired(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    let chi = user(&pool, "chi@example.com").await;
    let code = invite(&repo, an, "MEO-7K3QXD").await;
    link(&repo, chi, an, "MEO-9N5SZF").await;
    // Linking revoked An's code. Reopen it to reach the "inviter is linked"
    // check, as if the code had been created while An was linking.
    sqlx::query("UPDATE couple_invites SET revoked_at = NULL WHERE code = $1")
        .bind(code.as_str())
        .execute(&pool)
        .await
        .expect("reopen invite");

    let err = repo.redeem(&code, bo, t0()).await.unwrap_err();
    assert!(matches!(err, RedeemError::InvalidOrExpired), "{err:?}");
    assert_eq!(repo.active_couple(bo).await.expect("active_couple"), None);
    let an_couple = repo.partner_of(an).await.expect("partner_of");
    assert_eq!(an_couple.map(|(_, partner)| partner), Some(chi));
}

#[sqlx::test]
async fn redeem_revokes_redeemers_own_open_invite(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    let chi = user(&pool, "chi@example.com").await;
    let an_code = invite(&repo, an, "MEO-7K3QXD").await;
    let bo_code = invite(&repo, bo, "MEO-8M4RYE").await;

    repo.redeem(&an_code, bo, t0()).await.expect("redeem");

    assert_eq!(repo.open_invite(bo, t0()).await.expect("open_invite"), None);
    let err = repo.redeem(&bo_code, chi, t0()).await.unwrap_err();
    assert!(matches!(err, RedeemError::InvalidOrExpired), "{err:?}");
    let states = sqlx::query_as::<_, (String, bool, bool)>(
        r#"SELECT code, used_at IS NOT NULL, revoked_at IS NOT NULL
           FROM couple_invites ORDER BY code"#,
    )
    .fetch_all(&pool)
    .await
    .expect("read invites");
    assert_eq!(
        states,
        vec![
            ("MEO-7K3QXD".to_owned(), true, false),
            ("MEO-8M4RYE".to_owned(), false, true),
        ]
    );
}

#[sqlx::test]
async fn concurrent_redeems_of_one_code_yield_one_couple(pool: PgPool) {
    // The test pool is too small for eight redeems waiting at once plus the
    // gate and the poller, so the redeems get their own wider pool on the
    // same test database.
    let wide = PgPoolOptions::new()
        .max_connections(12)
        .connect_with((*pool.connect_options()).clone())
        .await
        .expect("connect wide pool");
    let repo = PgCoupleRepository::new(wide);
    // One redeemer has a lower id than An, so it locks its own row first and
    // An's second; the others lock An's row first.
    let low: Uuid = "00000000-0000-7000-8000-000000000001"
        .parse()
        .expect("valid uuid");
    sqlx::query(
        "INSERT INTO users (id, email, password_hash) VALUES ($1, 'low@example.com', 'hash')",
    )
    .bind(low)
    .execute(&pool)
    .await
    .expect("insert low-id user");
    let an = user(&pool, "an@example.com").await;
    assert!(low < an);
    let code = invite(&repo, an, "MEO-7K3QXD").await;
    let mut redeemers = vec![low];
    for i in 0..7 {
        redeemers.push(user(&pool, &format!("r{i}@example.com")).await);
    }

    // Hold An's row so that every redeem is waiting before any can proceed.
    let mut gate = pool.begin().await.expect("begin gate");
    sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR UPDATE")
        .bind(an)
        .execute(&mut *gate)
        .await
        .expect("lock inviter");
    let mut set = tokio::task::JoinSet::new();
    for &redeemer in &redeemers {
        let repo = repo.clone();
        let code = code.clone();
        set.spawn(async move { repo.redeem(&code, redeemer, t0()).await });
    }
    let waiters = i64::try_from(redeemers.len()).expect("few redeemers");
    wait_for_lock_waiters(&pool, waiters).await;
    gate.commit().await.expect("release gate");
    let mut linked = 0;
    while let Some(result) = set.join_next().await {
        match result.expect("task runs") {
            Ok(_) => linked += 1,
            Err(RedeemError::InvalidOrExpired) => {}
            Err(other) => panic!("unexpected error: {other:?}"),
        }
    }
    assert_eq!(linked, 1);
    assert_eq!(couple_count(&pool).await, 1);
}

#[sqlx::test]
async fn crossed_redeems_yield_one_couple_without_database_error(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    let an_code = invite(&repo, an, "MEO-7K3QXD").await;
    let bo_code = invite(&repo, bo, "MEO-8M4RYE").await;

    // Hold both user rows so the two redeems start waiting together, then
    // release them at once.
    let mut gate = pool.begin().await.expect("begin gate");
    sqlx::query("SELECT 1 FROM users WHERE id = ANY($1) FOR UPDATE")
        .bind(vec![an, bo])
        .execute(&mut *gate)
        .await
        .expect("lock users");
    let first = {
        let repo = repo.clone();
        tokio::spawn(async move { repo.redeem(&bo_code, an, t0()).await })
    };
    let second = {
        let repo = repo.clone();
        tokio::spawn(async move { repo.redeem(&an_code, bo, t0()).await })
    };
    wait_for_lock_waiters(&pool, 2).await;
    gate.commit().await.expect("release gate");

    let results = [
        first.await.expect("task runs"),
        second.await.expect("task runs"),
    ];
    let linked = results.iter().filter(|r| r.is_ok()).count();
    assert_eq!(linked, 1, "{results:?}");
    // The loser's own code was revoked by the winner's redeem.
    for result in &results {
        if let Err(error) = result {
            assert!(matches!(error, RedeemError::InvalidOrExpired), "{error:?}");
        }
    }
    assert_eq!(couple_count(&pool).await, 1);
    let an_partner = repo.partner_of(an).await.expect("partner_of");
    assert_eq!(an_partner.map(|(_, partner)| partner), Some(bo));
}

#[sqlx::test]
async fn set_anniversary_is_shared_and_none_when_single(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    let chi = user(&pool, "chi@example.com").await;
    link(&repo, an, bo, "MEO-7K3QXD").await;
    let date = NaiveDate::from_ymd_opt(2024, 2, 14).expect("valid date");

    let set = repo
        .set_anniversary(bo, Some(date))
        .await
        .expect("set_anniversary")
        .expect("Bình is linked");
    assert_eq!(set.anniversary_on, Some(date));
    assert_eq!(set.partner_id, an);
    let seen_by_an = repo.active_couple(an).await.expect("active_couple");
    assert_eq!(seen_by_an.and_then(|c| c.anniversary_on), Some(date));

    let cleared = repo
        .set_anniversary(an, None)
        .await
        .expect("set_anniversary")
        .expect("An is linked");
    assert_eq!(cleared.anniversary_on, None);
    assert_eq!(cleared.partner_id, bo);

    assert_eq!(
        repo.set_anniversary(chi, Some(date))
            .await
            .expect("set_anniversary"),
        None
    );
}

#[sqlx::test]
async fn unlink_sets_refresh_prompt_for_both_and_drops_update(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    let chi = user(&pool, "chi@example.com").await;
    link(&repo, an, bo, "MEO-7K3QXD").await;
    let later = t0() + Duration::hours(2);

    assert!(repo.unlink(bo, later).await.expect("unlink").is_some());
    assert_eq!(repo.active_couple(an).await.expect("active_couple"), None);
    assert_eq!(repo.active_couple(bo).await.expect("active_couple"), None);
    assert_eq!(repo.partner_of(an).await.expect("partner_of"), None);
    assert_eq!(prompts(&repo, an).await, vec![NotePromptKind::Refresh]);
    assert_eq!(prompts(&repo, bo).await, vec![NotePromptKind::Refresh]);
    // The couple is kept as history (P16).
    let unlinked_at =
        sqlx::query_scalar::<_, Option<DateTime<Utc>>>("SELECT unlinked_at FROM couples")
            .fetch_one(&pool)
            .await
            .expect("read couple");
    assert_eq!(unlinked_at, Some(later));
    assert!(
        repo.unlink(an, later)
            .await
            .expect("unlink again")
            .is_none()
    );

    // An links again while "refresh" is still pending: both prompts, refresh first.
    link(&repo, chi, an, "MEO-8M4RYE").await;
    assert_eq!(
        prompts(&repo, an).await,
        vec![NotePromptKind::Refresh, NotePromptKind::Update]
    );

    // Unlinking drops the pending "update" and keeps one "refresh".
    assert!(repo.unlink(chi, later).await.expect("unlink").is_some());
    assert_eq!(prompts(&repo, an).await, vec![NotePromptKind::Refresh]);
    assert_eq!(prompts(&repo, chi).await, vec![NotePromptKind::Refresh]);
}

#[sqlx::test]
async fn relink_adds_update_prompt_only_for_previously_linked_user(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    let chi = user(&pool, "chi@example.com").await;
    link(&repo, an, bo, "MEO-7K3QXD").await;
    assert!(repo.unlink(an, t0()).await.expect("unlink").is_some());
    for who in [an, bo] {
        assert!(
            repo.delete_prompt(who, NotePromptKind::Refresh)
                .await
                .expect("delete_prompt")
        );
        assert!(
            !repo
                .delete_prompt(who, NotePromptKind::Refresh)
                .await
                .expect("delete_prompt again")
        );
    }

    link(&repo, chi, an, "MEO-8M4RYE").await;

    assert_eq!(prompts(&repo, an).await, vec![NotePromptKind::Update]);
    assert!(prompts(&repo, chi).await.is_empty(), "Chi was never linked");
    assert!(prompts(&repo, bo).await.is_empty());
}

#[sqlx::test]
async fn database_rejects_second_active_membership(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    link(&repo, an, bo, "MEO-7K3QXD").await;

    let couple_id =
        sqlx::query_scalar::<_, Uuid>("INSERT INTO couples (linked_at) VALUES ($1) RETURNING id")
            .bind(t0())
            .fetch_one(&pool)
            .await
            .expect("insert couple");
    let err = sqlx::query("INSERT INTO couple_members (couple_id, user_id) VALUES ($1, $2)")
        .bind(couple_id)
        .bind(an)
        .execute(&pool)
        .await
        .unwrap_err();
    let constraint = err.as_database_error().and_then(|db| db.constraint());
    assert_eq!(constraint, Some("uq_couple_members_active_user"));
}

#[sqlx::test]
async fn both_partners_unlinking_at_once_end_the_couple_once(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    link(&repo, an, bo, "MEO-7K3QXD").await;
    let (couple_id, _) = repo
        .partner_of(an)
        .await
        .expect("partner_of")
        .expect("linked");

    // Hold the couple row so both unlinks wait, then release them together.
    let mut gate = pool.begin().await.expect("begin gate");
    sqlx::query("SELECT 1 FROM couples WHERE id = $1 FOR UPDATE")
        .bind(couple_id)
        .execute(&mut *gate)
        .await
        .expect("lock couple");
    let first = {
        let repo = repo.clone();
        tokio::spawn(async move { repo.unlink(an, t0()).await })
    };
    let second = {
        let repo = repo.clone();
        tokio::spawn(async move { repo.unlink(bo, t0()).await })
    };
    wait_for_lock_waiters(&pool, 2).await;
    gate.commit().await.expect("release gate");

    let mut outcomes = [
        first.await.expect("task runs").expect("unlink").is_some(),
        second.await.expect("task runs").expect("unlink").is_some(),
    ];
    outcomes.sort_unstable();
    assert_eq!(outcomes, [false, true]);
    assert_eq!(prompts(&repo, an).await, vec![NotePromptKind::Refresh]);
    assert_eq!(prompts(&repo, bo).await, vec![NotePromptKind::Refresh]);
    let rows = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM note_prompts")
        .fetch_one(&pool)
        .await
        .expect("count prompts");
    assert_eq!(rows, 2);
}

#[sqlx::test]
async fn set_anniversary_after_unlink_is_none(pool: PgPool) {
    let repo = PgCoupleRepository::new(pool.clone());
    let an = user(&pool, "an@example.com").await;
    let bo = user(&pool, "bo@example.com").await;
    link(&repo, an, bo, "MEO-7K3QXD").await;
    assert!(repo.unlink(an, t0()).await.expect("unlink").is_some());

    let date = NaiveDate::from_ymd_opt(2024, 2, 14).expect("valid date");
    for who in [an, bo] {
        assert_eq!(
            repo.set_anniversary(who, Some(date))
                .await
                .expect("set_anniversary"),
            None
        );
    }
    let stored = sqlx::query_scalar::<_, Option<NaiveDate>>("SELECT anniversary_on FROM couples")
        .fetch_one(&pool)
        .await
        .expect("read couple");
    assert_eq!(stored, None);
}

// ---------------------------------------------------------------------------
// API (plan 2, Task 7)
// ---------------------------------------------------------------------------

const PASSWORD: &str = "correct horse battery";
const COUPLE: &str = "/api/v1/couple";
const INVITES: &str = "/api/v1/couple/invites";
const REDEEM: &str = "/api/v1/couple/redeem";

/// Registers `email` and returns its access token.
async fn token_for(app: &TestApp, email: &str) -> String {
    let res = app.register(email, PASSWORD).await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["access_token"]
        .as_str()
        .expect("access_token is a string")
        .to_owned()
}

/// Signs `email` in again (after the fake clock moved past the access token
/// lifetime) and returns a fresh access token.
async fn sign_in(app: &TestApp, email: &str) -> String {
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

async fn api_user_id(app: &TestApp, token: &str) -> Uuid {
    let res = app.get("/api/v1/me").bearer(token).send().await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res.body["id"]
        .as_str()
        .expect("id is a string")
        .parse()
        .expect("id is a UUID")
}

async fn status(app: &TestApp, token: &str) -> TestResponse {
    let res = app.get(COUPLE).bearer(token).send().await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res
}

/// `POST /couple/invites`; returns the code.
async fn api_invite(app: &TestApp, token: &str) -> String {
    let res = app.post(INVITES).bearer(token).send().await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    res.body["code"].as_str().expect("code").to_owned()
}

fn redeem_request(app: &TestApp, token: &str, code: &str) -> TestRequest {
    app.post(REDEEM)
        .bearer(token)
        .json(&json!({ "code": code }))
}

async fn redeem(app: &TestApp, token: &str, code: &str) -> TestResponse {
    redeem_request(app, token, code).send().await
}

fn assert_code_error(res: &TestResponse, code: &str) {
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", res.text);
    assert_eq!(
        res.body["error"]["fields"],
        json!({ "code": [code] }),
        "{}",
        res.text
    );
}

fn assert_error(res: &TestResponse, status: StatusCode, code: &str) {
    assert_eq!(res.status, status, "{}", res.text);
    assert_eq!(res.body["error"]["code"], code, "{}", res.text);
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

fn assert_linked_with(res: &TestResponse, partner_email: &str) {
    assert_eq!(
        keys(&res.body),
        [
            "anniversary_on",
            "linked_at",
            "partner_email",
            "partner_nickname",
            "status"
        ],
        "{}",
        res.text
    );
    assert_eq!(res.body["status"], "linked");
    assert_eq!(res.body["partner_email"], partner_email);
}

#[sqlx::test]
async fn a_creates_code_b_redeems_both_see_linked_status(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = token_for(&app, "an@example.com").await;
    let bo = token_for(&app, "bo@example.com").await;

    let code = api_invite(&app, &an).await;
    let linked = redeem(&app, &bo, &code).await;
    assert_eq!(linked.status, StatusCode::CREATED, "{}", linked.text);
    assert_linked_with(&linked, "an@example.com");
    assert_eq!(linked.body["linked_at"], "2026-11-25T09:00:00Z");
    assert_eq!(linked.body["anniversary_on"], Value::Null);

    assert_linked_with(&status(&app, &an).await, "bo@example.com");
    assert_linked_with(&status(&app, &bo).await, "an@example.com");
    assert_eq!(couple_count(&pool).await, 1);

    // The used code cannot link anyone else.
    let chi = token_for(&app, "chi@example.com").await;
    assert_code_error(&redeem(&app, &chi, &code).await, "invalid_or_expired");
}

#[sqlx::test]
async fn status_shows_open_invite_and_its_link(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;

    let single = status(&app, &an).await;
    assert_eq!(single.body, json!({ "status": "single", "invite": null }));

    let created = app.post(INVITES).bearer(&an).send().await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.text);
    assert_eq!(keys(&created.body), ["code", "expires_at", "link"]);
    let code = created.body["code"].as_str().expect("code").to_owned();
    InviteCode::from_stored(&code).expect("canonical MEO-XXXXXX");
    assert_eq!(
        created.body["link"],
        format!("http://localhost:5173/link?code={code}")
    );
    assert_eq!(created.body["expires_at"], "2026-11-26T09:00:00Z");

    let shown = status(&app, &an).await;
    assert_eq!(keys(&shown.body), ["invite", "status"]);
    assert_eq!(shown.body["status"], "single");
    assert_eq!(shown.body["invite"], created.body);

    // A new code replaces the old one, which stops working.
    let newer = api_invite(&app, &an).await;
    assert_ne!(newer, code);
    assert_eq!(status(&app, &an).await.body["invite"]["code"], newer);
    let bo = token_for(&app, "bo@example.com").await;
    assert_code_error(&redeem(&app, &bo, &code).await, "invalid_or_expired");

    // After 24 hours the code is gone from the status and cannot be used.
    app.clock.advance(Duration::hours(24));
    let an = sign_in(&app, "an@example.com").await;
    let bo = sign_in(&app, "bo@example.com").await;
    assert_eq!(
        status(&app, &an).await.body,
        json!({ "status": "single", "invite": null })
    );
    assert_code_error(&redeem(&app, &bo, &newer).await, "invalid_or_expired");
}

#[sqlx::test]
async fn redeem_accepts_code_typed_loosely(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;
    let bo = token_for(&app, "bo@example.com").await;

    let code = api_invite(&app, &an).await;
    let body = code.strip_prefix("MEO-").expect("prefix").to_lowercase();
    let loose = format!("meo {}-{}", &body[..3], &body[3..]);
    let linked = redeem(&app, &bo, &loose).await;
    assert_eq!(linked.status, StatusCode::CREATED, "{}", linked.text);
    assert_linked_with(&linked, "an@example.com");
}

#[sqlx::test]
async fn redeem_error_codes_for_invalid_own_and_already_linked(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;
    let bo = token_for(&app, "bo@example.com").await;
    let chi = token_for(&app, "chi@example.com").await;

    // Not a code, or too long to be one.
    let too_long = "7".repeat(65);
    for garbage in ["xin chào", "MEO-7K3QX0", "", too_long.as_str()] {
        assert_code_error(&redeem(&app, &bo, garbage).await, "invalid_format");
    }
    // Well formed but unknown.
    assert_code_error(&redeem(&app, &bo, "MEO-7K3QXD").await, "invalid_or_expired");

    let an_code = api_invite(&app, &an).await;
    assert_code_error(&redeem(&app, &an, &an_code).await, "own_code");

    let linked = redeem(&app, &bo, &an_code).await;
    assert_eq!(linked.status, StatusCode::CREATED, "{}", linked.text);

    // Bo is linked now: redeeming Chi's code and opening a code both fail.
    let chi_code = api_invite(&app, &chi).await;
    assert_error(
        &redeem(&app, &bo, &chi_code).await,
        StatusCode::CONFLICT,
        "already_linked",
    );
    for token in [&an, &bo] {
        assert_error(
            &app.post(INVITES).bearer(token).send().await,
            StatusCode::CONFLICT,
            "already_linked",
        );
    }
    // The failed redeem left Chi's code open.
    assert_eq!(status(&app, &chi).await.body["invite"]["code"], chi_code);

    // A missing `code` is malformed JSON.
    let missing = app.post(REDEEM).bearer(&bo).json(&json!({})).send().await;
    assert_error(&missing, StatusCode::BAD_REQUEST, "invalid_json");
}

#[sqlx::test]
async fn eleventh_redeem_in_an_hour_is_rate_limited(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;
    let bo = token_for(&app, "bo@example.com").await;
    let chi = token_for(&app, "chi@example.com").await;
    let code = api_invite(&app, &an).await;

    for _ in 0..10 {
        assert_code_error(&redeem(&app, &bo, "rác").await, "invalid_format");
    }
    // The 11th attempt is refused even with a valid code.
    let limited = redeem(&app, &bo, &code).await;
    assert_error(&limited, StatusCode::TOO_MANY_REQUESTS, "rate_limited");
    assert_eq!(
        limited.headers.get("retry-after").map(|v| v.as_bytes()),
        Some(&b"3600"[..])
    );
    assert_eq!(status(&app, &bo).await.body["status"], "single");

    // The limit is per account: Chi, from the same address, still can.
    let linked = redeem(&app, &chi, &code).await;
    assert_eq!(linked.status, StatusCode::CREATED, "{}", linked.text);

    // An hour later Bo may try again.
    app.clock.advance(Duration::minutes(61));
    let bo = sign_in(&app, "bo@example.com").await;
    assert_code_error(&redeem(&app, &bo, "rác").await, "invalid_format");
}

#[sqlx::test]
async fn thirty_first_redeem_from_one_ip_is_rate_limited(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut tokens = Vec::new();
    for i in 0..4 {
        tokens.push(token_for(&app, &format!("u{i}@example.com")).await);
    }
    // 3 accounts x 10 attempts = 30 from one address.
    for token in &tokens[..3] {
        for _ in 0..10 {
            assert_code_error(&redeem(&app, token, "rác").await, "invalid_format");
        }
    }
    let limited = redeem(&app, &tokens[3], "rác").await;
    assert_error(&limited, StatusCode::TOO_MANY_REQUESTS, "rate_limited");
}

/// Holds the `users` rows of `ids` so redeems that need them wait, sends
/// `requests` concurrently, releases the rows once all of them wait, and
/// returns the responses in order.
async fn run_while_users_locked(
    pool: &PgPool,
    ids: &[Uuid],
    requests: Vec<TestRequest>,
) -> Vec<TestResponse> {
    let mut gate = pool.begin().await.expect("begin gate");
    sqlx::query("SELECT 1 FROM users WHERE id = ANY($1) FOR UPDATE")
        .bind(ids)
        .execute(&mut *gate)
        .await
        .expect("lock users");
    // `#[sqlx::test]` pools hold at most 5 connections: the gate, one per
    // waiting redeem transaction and the `pg_stat_activity` poller. More
    // than 3 requests would starve the poller and time out.
    assert!(
        requests.len() <= 3,
        "the test pool fits at most 3 concurrent redeems"
    );
    let waiters = i64::try_from(requests.len()).expect("few requests");
    let handles: Vec<_> = requests
        .into_iter()
        .map(|request| tokio::spawn(request.send()))
        .collect();
    wait_for_lock_waiters(pool, waiters).await;
    gate.commit().await.expect("release gate");
    let mut responses = Vec::new();
    for handle in handles {
        responses.push(handle.await.expect("request task runs"));
    }
    responses
}

/// Exactly one 201 and, for the others, 422 `invalid_or_expired`.
fn assert_one_link_others_invalid(responses: &[TestResponse]) {
    let created = responses
        .iter()
        .filter(|res| res.status == StatusCode::CREATED)
        .count();
    assert_eq!(created, 1, "{responses:?}");
    for res in responses
        .iter()
        .filter(|res| res.status != StatusCode::CREATED)
    {
        assert_code_error(res, "invalid_or_expired");
    }
}

#[sqlx::test]
async fn concurrent_redeems_of_one_code_create_one_couple(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = token_for(&app, "an@example.com").await;
    let bo = token_for(&app, "bo@example.com").await;
    let chi = token_for(&app, "chi@example.com").await;
    let an_id = api_user_id(&app, &an).await;
    let code = api_invite(&app, &an).await;

    let responses = run_while_users_locked(
        &pool,
        &[an_id],
        vec![
            redeem_request(&app, &bo, &code),
            redeem_request(&app, &chi, &code),
        ],
    )
    .await;
    assert_one_link_others_invalid(&responses);
    assert_eq!(couple_count(&pool).await, 1);
    assert_eq!(status(&app, &an).await.body["status"], "linked");
}

#[sqlx::test]
async fn crossed_redeems_create_one_couple(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let an = token_for(&app, "an@example.com").await;
    let bo = token_for(&app, "bo@example.com").await;
    let an_id = api_user_id(&app, &an).await;
    let bo_id = api_user_id(&app, &bo).await;
    let an_code = api_invite(&app, &an).await;
    let bo_code = api_invite(&app, &bo).await;

    // An enters Bo's code while Bo enters An's.
    let responses = run_while_users_locked(
        &pool,
        &[an_id, bo_id],
        vec![
            redeem_request(&app, &an, &bo_code),
            redeem_request(&app, &bo, &an_code),
        ],
    )
    .await;
    assert_one_link_others_invalid(&responses);
    assert_eq!(couple_count(&pool).await, 1);
    assert_linked_with(&status(&app, &an).await, "bo@example.com");
    assert_linked_with(&status(&app, &bo).await, "an@example.com");
}

#[sqlx::test]
async fn either_partner_can_set_and_clear_anniversary(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;
    let bo = token_for(&app, "bo@example.com").await;
    app.link(&an, &bo).await;

    let set = app
        .patch(COUPLE)
        .bearer(&an)
        .json(&json!({ "anniversary_on": "2024-02-14" }))
        .send()
        .await;
    assert_eq!(set.status, StatusCode::OK, "{}", set.text);
    assert_linked_with(&set, "bo@example.com");
    assert_eq!(set.body["anniversary_on"], "2024-02-14");
    assert_eq!(status(&app, &bo).await.body["anniversary_on"], "2024-02-14");

    // The test clock is 2026-11-25 in Vietnam: today and 1950-01-01 are
    // fine, tomorrow and 1949-12-31 are not.
    for (date, ok) in [
        ("2026-11-25", true),
        ("2026-11-26", false),
        ("1950-01-01", true),
        ("1949-12-31", false),
    ] {
        let res = app
            .patch(COUPLE)
            .bearer(&bo)
            .json(&json!({ "anniversary_on": date }))
            .send()
            .await;
        if ok {
            assert_eq!(res.status, StatusCode::OK, "{date}: {}", res.text);
            assert_eq!(res.body["anniversary_on"], date);
        } else {
            assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{date}");
            assert_eq!(
                res.body["error"]["fields"],
                json!({ "anniversary_on": ["out_of_range"] })
            );
        }
    }

    let cleared = app
        .patch(COUPLE)
        .bearer(&bo)
        .json(&json!({ "anniversary_on": null }))
        .send()
        .await;
    assert_eq!(cleared.status, StatusCode::OK, "{}", cleared.text);
    assert_eq!(cleared.body["anniversary_on"], Value::Null);
    assert_eq!(status(&app, &an).await.body["anniversary_on"], Value::Null);

    // Missing field, malformed date, unknown field.
    let missing = app.patch(COUPLE).bearer(&an).json(&json!({})).send().await;
    assert_eq!(missing.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        missing.body["error"]["fields"],
        json!({ "anniversary_on": ["required"] })
    );
    for body in [
        json!({ "anniversary_on": "14/02/2024" }),
        json!({ "anniversary_on": "2024-02-30" }),
        json!({ "anniversary_on": null, "partner_id": "x" }),
    ] {
        let res = app.patch(COUPLE).bearer(&an).json(&body).send().await;
        assert_error(&res, StatusCode::BAD_REQUEST, "invalid_json");
    }

    // A single user has no couple to change.
    let chi = token_for(&app, "chi@example.com").await;
    let single = app
        .patch(COUPLE)
        .bearer(&chi)
        .json(&json!({ "anniversary_on": "2024-02-14" }))
        .send()
        .await;
    assert_error(&single, StatusCode::NOT_FOUND, "not_found");
}

#[sqlx::test]
async fn either_partner_can_unlink_and_both_become_single(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;
    let bo = token_for(&app, "bo@example.com").await;
    app.link(&an, &bo).await;

    let unlinked = app.delete(COUPLE).bearer(&bo).send().await;
    assert_eq!(unlinked.status, StatusCode::NO_CONTENT, "{}", unlinked.text);
    for token in [&an, &bo] {
        assert_eq!(
            status(&app, token).await.body,
            json!({ "status": "single", "invite": null })
        );
        assert_error(
            &app.delete(COUPLE).bearer(token).send().await,
            StatusCode::NOT_FOUND,
            "not_found",
        );
    }

    // They can link again, the other way round.
    app.link(&bo, &an).await;
    assert_linked_with(&status(&app, &an).await, "bo@example.com");
}

#[sqlx::test]
async fn couple_response_never_contains_gender(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;
    let bo = token_for(&app, "bo@example.com").await;
    for (token, gender) in [(&an, "female"), (&bo, "prefer_not_to_say")] {
        let res = app
            .patch("/api/v1/me")
            .bearer(token)
            .json(&json!({ "gender": gender }))
            .send()
            .await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    }
    app.link(&an, &bo).await;

    for (token, partner_gender) in [(&an, "prefer_not_to_say"), (&bo, "female")] {
        let res = status(&app, token).await;
        assert!(!res.text.contains("gender"), "{}", res.text);
        assert!(!res.text.contains(partner_gender), "{}", res.text);
        assert_eq!(
            keys(&res.body),
            [
                "anniversary_on",
                "linked_at",
                "partner_email",
                "partner_nickname",
                "status"
            ]
        );
    }
}

#[sqlx::test]
async fn routes_require_token_and_are_no_store(pool: PgPool) {
    let app = TestApp::new(pool);
    let an = token_for(&app, "an@example.com").await;
    let date = json!({ "anniversary_on": "2024-02-14" });
    let code = json!({ "code": "MEO-7K3QXD" });

    let anonymous = [
        app.get(COUPLE).send().await,
        app.post(INVITES).send().await,
        app.post(REDEEM).json(&code).send().await,
        app.patch(COUPLE).json(&date).send().await,
        app.delete(COUPLE).send().await,
        // A bad token is no better than none.
        app.get(COUPLE).bearer("not-a-jwt").send().await,
    ];
    for res in &anonymous {
        assert_error(res, StatusCode::UNAUTHORIZED, "unauthorized");
    }

    let signed_in = [
        app.get(COUPLE).bearer(&an).send().await,
        app.post(INVITES).bearer(&an).send().await,
        app.post(REDEEM).bearer(&an).json(&code).send().await, // 422
        app.patch(COUPLE).bearer(&an).json(&date).send().await, // 404
        app.delete(COUPLE).bearer(&an).send().await,           // 404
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
async fn openapi_documents_couples(pool: PgPool) {
    let res = TestApp::new(pool).get("/api/v1/openapi.json").send().await;
    assert_eq!(res.status, StatusCode::OK);
    for (path, method) in [
        (COUPLE, "get"),
        (COUPLE, "patch"),
        (COUPLE, "delete"),
        ("/api/v1/couple/partner-nickname", "put"),
        (INVITES, "post"),
        (REDEEM, "post"),
    ] {
        assert!(
            res.body["paths"][path][method].is_object(),
            "missing {method} {path}"
        );
    }
    // Nullable fields are still always present.
    let variants = res.body["components"]["schemas"]["CoupleResponse"]["oneOf"]
        .as_array()
        .expect("CoupleResponse is a oneOf");
    for (status, field) in [
        ("single", "invite"),
        ("linked", "anniversary_on"),
        ("linked", "partner_nickname"),
    ] {
        let variant = variants
            .iter()
            .find(|v| v["properties"]["status"]["enum"] == json!([status]))
            .unwrap_or_else(|| panic!("no {status} variant: {variants:?}"));
        let required = variant["required"].as_array().expect("required list");
        assert!(required.contains(&json!(field)), "{status}: {required:?}");
        assert!(
            required.contains(&json!("status")),
            "{status}: {required:?}"
        );
    }
    for schema in [
        "CoupleResponse",
        "InviteResponse",
        "RedeemRequest",
        "UpdateCoupleRequest",
        "SetPartnerNicknameRequest",
    ] {
        assert!(
            res.body["components"]["schemas"][schema].is_object(),
            "{schema} missing"
        );
    }
}
