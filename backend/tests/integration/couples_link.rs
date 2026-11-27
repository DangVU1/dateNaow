//! Couples: invite codes, linking and unlinking (plan 2, Task 6: repository
//! level). The API tests of Task 7 are added to this file later.

use std::time::Duration as StdDuration;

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

    assert!(repo.unlink(bo, later).await.expect("unlink"));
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
    assert!(!repo.unlink(an, later).await.expect("unlink again"));

    // An links again while "refresh" is still pending: both prompts, refresh first.
    link(&repo, chi, an, "MEO-8M4RYE").await;
    assert_eq!(
        prompts(&repo, an).await,
        vec![NotePromptKind::Refresh, NotePromptKind::Update]
    );

    // Unlinking drops the pending "update" and keeps one "refresh".
    assert!(repo.unlink(chi, later).await.expect("unlink"));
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
    assert!(repo.unlink(an, t0()).await.expect("unlink"));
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
        first.await.expect("task runs").expect("unlink"),
        second.await.expect("task runs").expect("unlink"),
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
    assert!(repo.unlink(an, t0()).await.expect("unlink"));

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
