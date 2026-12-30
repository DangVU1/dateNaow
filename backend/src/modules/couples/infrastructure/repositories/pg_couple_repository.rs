//! PostgreSQL implementation of `CoupleRepository`. All SQL for the
//! `couples`, `couple_members`, `couple_invites` and `note_prompts` tables
//! lives here. Every write runs in one transaction. "Refresh notes" also
//! deletes rows of `partner_notes` and `wishes` through those modules'
//! `*_in_tx` functions (P29), and the user's birthday occasion states and
//! chosen-gift history through `gifts::infrastructure::
//! delete_for_refresh_in_tx` (P62, DECISIONS #63). Unlinking
//! cancels the couple's upcoming date plans through `date_plans::
//! infrastructure::cancel_upcoming_for_couple_in_tx` (P41) and deletes both
//! members' gift occasion states through `gifts::infrastructure::
//! delete_occasions_for_users_in_tx` (P62); linking deletes them too
//! (DECISIONS #60).
//!
//! Concurrency (plan 2, Review Focus #3): `redeem` locks the `users` rows of
//! both the inviter and the redeemer (`FOR NO KEY UPDATE`, lower id first)
//! before it touches any invite or membership. Every other write that a
//! redeem makes (the invite rows of these two users, their membership rows)
//! is therefore done by at most one redeem at a time, so two redeems that
//! share a person run one after the other instead of deadlocking:
//! - two people redeeming one code: the second finds the code used;
//! - A redeeming B's code while B redeems A's: the second finds its code
//!   revoked by the first.
//!
//! `replace_invite` locks the user's row the same way and checks under it
//! that the user is not linked, so it cannot open an invite while a redeem
//! links that user.
//!
//! The partial unique index `uq_couple_members_active_user` stays the last
//! line of defence; a violation is reported as `AlreadyLinked`.
//!
//! **Lock-order rule (for this and later plans):** a transaction that locks
//! `users` rows does so first, lower id first, and only then touches
//! `couples`, `couple_members` or `couple_invites`. Never lock a `users` row
//! after touching those tables, or two transactions can deadlock.

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::modules::couples::domain::{
    CoupleRepoError, CoupleRepository, CoupleView, InviteCode, NotePromptKind, OpenInvite,
    PartnerNickname, RedeemError,
};
use crate::modules::users::domain::Email;
use crate::modules::{date_plans, gifts, partner_notes, wishes};

/// Any invite ever created has a unique code.
const UQ_INVITES_CODE: &str = "uq_couple_invites_code";
/// At most one open (not used, not revoked) invite per inviter.
const UQ_INVITES_OPEN_INVITER: &str = "uq_couple_invites_open_inviter";
/// At most one active couple per user (P16).
const UQ_MEMBERS_ACTIVE_USER: &str = "uq_couple_members_active_user";

#[derive(Debug, Clone)]
pub struct PgCoupleRepository {
    pool: PgPool,
}

impl PgCoupleRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Database shape of a user's active couple; mapped to `CoupleView`.
struct CoupleRow {
    couple_id: Uuid,
    partner_id: Uuid,
    partner_email: String,
    linked_at: DateTime<Utc>,
    anniversary_on: Option<NaiveDate>,
    /// The viewer's own nickname for the partner (`me.partner_nickname`).
    partner_nickname: Option<String>,
}

impl TryFrom<CoupleRow> for CoupleView {
    type Error = CoupleRepoError;

    fn try_from(row: CoupleRow) -> Result<Self, Self::Error> {
        Ok(Self {
            couple_id: row.couple_id,
            partner_id: row.partner_id,
            partner_email: Email::parse(&row.partner_email).map_err(corrupt)?,
            linked_at: row.linked_at,
            anniversary_on: row.anniversary_on,
            partner_nickname: row.partner_nickname.map(PartnerNickname::from_stored),
        })
    }
}

struct InviteRow {
    code: String,
    expires_at: DateTime<Utc>,
}

impl TryFrom<InviteRow> for OpenInvite {
    type Error = CoupleRepoError;

    fn try_from(row: InviteRow) -> Result<Self, Self::Error> {
        Ok(Self {
            code: InviteCode::from_stored(&row.code).map_err(corrupt)?,
            expires_at: row.expires_at,
        })
    }
}

/// The active couple of `user_id` as that user sees it. The nickname is the
/// one in the user's own row (`me`), never the partner's (DECISIONS #34).
async fn active_couple_on(
    conn: &mut PgConnection,
    user_id: Uuid,
) -> Result<Option<CoupleView>, CoupleRepoError> {
    sqlx::query_as!(
        CoupleRow,
        r#"SELECT c.id AS couple_id, p.user_id AS partner_id, u.email AS partner_email,
                  c.linked_at, c.anniversary_on, me.partner_nickname
           FROM couple_members me
           JOIN couples c ON c.id = me.couple_id
           JOIN couple_members p ON p.couple_id = me.couple_id AND p.user_id <> me.user_id
           JOIN users u ON u.id = p.user_id
           WHERE me.user_id = $1 AND me.left_at IS NULL"#,
        user_id,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(database)?
    .map(CoupleView::try_from)
    .transpose()
}

async fn is_linked(conn: &mut PgConnection, user_id: Uuid) -> Result<bool, CoupleRepoError> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (
               SELECT 1 FROM couple_members WHERE user_id = $1 AND left_at IS NULL
           ) AS "linked!""#,
        user_id,
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(database)
}

/// Locks the `users` rows of `a` and `b`, lower id first, so every redeem
/// takes them in the same order. `FOR NO KEY UPDATE` does not block foreign
/// keys (`FOR KEY SHARE`) that other modules take on these rows.
async fn lock_users(conn: &mut PgConnection, a: Uuid, b: Uuid) -> Result<(), CoupleRepoError> {
    let (first, second) = if a <= b { (a, b) } else { (b, a) };
    for id in [Some(first), (first != second).then_some(second)]
        .into_iter()
        .flatten()
    {
        sqlx::query_scalar!("SELECT id FROM users WHERE id = $1 FOR NO KEY UPDATE", id)
            .fetch_optional(&mut *conn)
            .await
            .map_err(database)?;
    }
    Ok(())
}

/// The "refresh notes" step on a transaction the caller controls (P25, P29):
/// deletes the user's "refresh" prompt and, only if it was pending, the
/// user's partner notes, partner birthday and wishes, the user's birthday
/// occasion states (DECISIONS #63), and the chosen-gift history of the
/// couples the user left and of the user's unlinked time (P62; never the
/// active couple's). Returns whether the prompt was pending. Run it inside
/// a transaction: if any delete fails, the caller's rollback restores
/// everything, prompt included.
///
/// The prompt is deleted first and gates the wipe: a concurrent call for the
/// same user waits on the prompt row and then deletes nothing, so a double
/// "yes" cannot wipe data written after the first one. Locks no `users` row
/// and only reads `couple_members` (for the couples the user left), so the
/// lock-order rule is kept.
///
/// If an unlink runs at the same time, its `ON CONFLICT DO NOTHING` insert
/// can still see the old "refresh" row being deleted here, so no new
/// "refresh" prompt is left. Accepted: this refresh has just wiped all of
/// the user's notes and wishes anyway.
pub async fn refresh_notes_in_tx(
    conn: &mut PgConnection,
    user_id: Uuid,
) -> Result<bool, CoupleRepoError> {
    let deleted = sqlx::query!(
        "DELETE FROM note_prompts WHERE user_id = $1 AND kind = 'refresh'",
        user_id,
    )
    .execute(&mut *conn)
    .await
    .map_err(database)?;
    if deleted.rows_affected() == 0 {
        return Ok(false);
    }
    // The other modules' errors are boxed as a storage error, whose `Debug`
    // prints only the `Display` chain, never row values.
    partner_notes::infrastructure::delete_all_for_author_in_tx(conn, user_id)
        .await
        .map_err(|error| CoupleRepoError::Database(Box::new(error)))?;
    wishes::infrastructure::delete_all_for_owner_in_tx(conn, user_id)
        .await
        .map_err(|error| CoupleRepoError::Database(Box::new(error)))?;
    // Lock order: users → couples/couple_members → date_plans →
    // date_plan_* → gift_* (P62): the gift rows go last.
    gifts::infrastructure::delete_for_refresh_in_tx(conn, user_id)
        .await
        .map_err(|error| CoupleRepoError::Database(Box::new(error)))?;
    Ok(true)
}

impl CoupleRepository for PgCoupleRepository {
    async fn active_couple(&self, user_id: Uuid) -> Result<Option<CoupleView>, CoupleRepoError> {
        let mut conn = self.pool.acquire().await.map_err(database)?;
        active_couple_on(&mut conn, user_id).await
    }

    async fn open_invite(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Option<OpenInvite>, CoupleRepoError> {
        sqlx::query_as!(
            InviteRow,
            r#"SELECT code, expires_at FROM couple_invites
               WHERE inviter_id = $1 AND used_at IS NULL AND revoked_at IS NULL
                 AND expires_at > $2"#,
            user_id,
            now,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database)?
        .map(OpenInvite::try_from)
        .transpose()
    }

    async fn replace_invite(
        &self,
        user_id: Uuid,
        code: &InviteCode,
        now: DateTime<Utc>,
        expires_at: DateTime<Utc>,
    ) -> Result<OpenInvite, CoupleRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        lock_users(&mut tx, user_id, user_id).await?;
        if is_linked(&mut tx, user_id).await? {
            return Err(CoupleRepoError::AlreadyLinked);
        }
        // Expired invites count as open for the unique index, so they are
        // revoked too.
        sqlx::query!(
            r#"UPDATE couple_invites SET revoked_at = $2
               WHERE inviter_id = $1 AND used_at IS NULL AND revoked_at IS NULL"#,
            user_id,
            now,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        let row = sqlx::query_as!(
            InviteRow,
            r#"INSERT INTO couple_invites (inviter_id, code, created_at, expires_at)
               VALUES ($1, $2, $3, $4)
               RETURNING code, expires_at"#,
            user_id,
            code.as_str(),
            now,
            expires_at,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| match violated_constraint(&error) {
            Some(UQ_INVITES_CODE) => CoupleRepoError::CodeCollision,
            Some(UQ_INVITES_OPEN_INVITER) => CoupleRepoError::ConcurrentReplace,
            _ => database(error),
        })?;
        tx.commit().await.map_err(database)?;
        row.try_into()
    }

    async fn redeem(
        &self,
        code: &InviteCode,
        redeemer_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<CoupleView, RedeemError> {
        let mut tx = self.pool.begin().await.map_err(database)?;

        // The inviter never changes, so it can be read before any lock.
        let Some(inviter_id) = sqlx::query_scalar!(
            "SELECT inviter_id FROM couple_invites WHERE code = $1",
            code.as_str(),
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(database)?
        else {
            return Err(RedeemError::InvalidOrExpired);
        };
        lock_users(&mut tx, inviter_id, redeemer_id).await?;

        let Some(invite) = sqlx::query!(
            r#"SELECT id, expires_at, used_at, revoked_at FROM couple_invites
               WHERE code = $1 FOR UPDATE"#,
            code.as_str(),
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(database)?
        else {
            return Err(RedeemError::InvalidOrExpired);
        };
        if invite.used_at.is_some() || invite.revoked_at.is_some() || invite.expires_at <= now {
            return Err(RedeemError::InvalidOrExpired);
        }
        if inviter_id == redeemer_id {
            return Err(RedeemError::OwnCode);
        }
        if is_linked(&mut tx, inviter_id).await? {
            return Err(RedeemError::InvalidOrExpired);
        }
        if is_linked(&mut tx, redeemer_id).await? {
            return Err(RedeemError::AlreadyLinked);
        }

        let couple_id = sqlx::query_scalar!(
            "INSERT INTO couples (linked_at) VALUES ($1) RETURNING id",
            now,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(database)?;
        let (first, second) = if inviter_id < redeemer_id {
            (inviter_id, redeemer_id)
        } else {
            (redeemer_id, inviter_id)
        };
        sqlx::query!(
            "INSERT INTO couple_members (couple_id, user_id) VALUES ($1, $2), ($1, $3)",
            couple_id,
            first,
            second,
        )
        .execute(&mut *tx)
        .await
        .map_err(|error| match violated_constraint(&error) {
            Some(UQ_MEMBERS_ACTIVE_USER) => RedeemError::AlreadyLinked,
            _ => database(error).into(),
        })?;

        sqlx::query!(
            "UPDATE couple_invites SET used_at = $2 WHERE id = $1",
            invite.id,
            now,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        let members = [inviter_id, redeemer_id];
        sqlx::query!(
            r#"UPDATE couple_invites SET revoked_at = $2
               WHERE inviter_id = ANY($1) AND used_at IS NULL AND revoked_at IS NULL"#,
            &members[..],
            now,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        // "update" only for someone who was linked before (P25).
        sqlx::query!(
            r#"INSERT INTO note_prompts (user_id, kind, created_at)
               SELECT t.user_id, 'update', $2
               FROM unnest($1::uuid[]) AS t (user_id)
               WHERE EXISTS (
                   SELECT 1 FROM couple_members m
                   WHERE m.user_id = t.user_id AND m.left_at IS NOT NULL
               )
               ON CONFLICT (user_id, kind) DO NOTHING"#,
            &members[..],
            now,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;

        // Lock order: users → couples/couple_members → gift_* (P62). Both
        // users' occasion states belong to their time before this couple
        // (DECISIONS #60); the chosen-gift history stays.
        gifts::infrastructure::delete_occasions_for_users_in_tx(&mut tx, &members)
            .await
            .map_err(|error| CoupleRepoError::Database(Box::new(error)))?;

        let view = active_couple_on(&mut tx, redeemer_id)
            .await?
            .ok_or_else(|| corrupt_msg("new couple is not visible to the redeemer"))?;
        tx.commit().await.map_err(database)?;
        Ok(view)
    }

    async fn set_anniversary(
        &self,
        user_id: Uuid,
        anniversary_on: Option<NaiveDate>,
    ) -> Result<Option<CoupleView>, CoupleRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        let updated = sqlx::query!(
            r#"UPDATE couples SET anniversary_on = $2
               WHERE unlinked_at IS NULL AND id = (
                   SELECT couple_id FROM couple_members
                   WHERE user_id = $1 AND left_at IS NULL
               )"#,
            user_id,
            anniversary_on,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        if updated.rows_affected() == 0 {
            return Ok(None);
        }
        let view = active_couple_on(&mut tx, user_id).await?;
        tx.commit().await.map_err(database)?;
        Ok(view)
    }

    async fn set_partner_nickname(
        &self,
        user_id: Uuid,
        nickname: Option<&PartnerNickname>,
    ) -> Result<Option<CoupleView>, CoupleRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        // Only the caller's own active row. Locks just that `couple_members`
        // row and no `users` row, so the lock order is kept; a concurrent
        // unlink either waits for this commit (and then clears the nickname)
        // or commits first, and then no active row is left here (`None`).
        let updated = sqlx::query!(
            r#"UPDATE couple_members SET partner_nickname = $2
               WHERE user_id = $1 AND left_at IS NULL"#,
            user_id,
            nickname.map(PartnerNickname::as_str),
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        if updated.rows_affected() == 0 {
            return Ok(None);
        }
        let view = active_couple_on(&mut tx, user_id).await?;
        tx.commit().await.map_err(database)?;
        Ok(view)
    }

    async fn nickname_for_partner(
        &self,
        user_id: Uuid,
        couple_id: Uuid,
    ) -> Result<Option<PartnerNickname>, CoupleRepoError> {
        let stored = sqlx::query_scalar!(
            r#"SELECT partner_nickname FROM couple_members
               WHERE couple_id = $1 AND user_id = $2 AND left_at IS NULL"#,
            couple_id,
            user_id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database)?
        .flatten();
        Ok(stored.map(PartnerNickname::from_stored))
    }

    async fn unlink(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Option<Vec<Uuid>>, CoupleRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        let Some(couple_id) = sqlx::query_scalar!(
            "SELECT couple_id FROM couple_members WHERE user_id = $1 AND left_at IS NULL",
            user_id,
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(database)?
        else {
            return Ok(None);
        };
        // Locks the couple row: a concurrent unlink by the partner waits here
        // and then finds the couple already ended. Every date plan write on
        // this couple's plans waits here too (it takes `couples ... FOR
        // SHARE` first, P41).
        let ended = sqlx::query!(
            "UPDATE couples SET unlinked_at = $2 WHERE id = $1 AND unlinked_at IS NULL",
            couple_id,
            now,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        if ended.rows_affected() == 0 {
            return Ok(None);
        }
        // The rows are kept as history; the private nicknames are not
        // (DECISIONS #34: they disappear on unlinking).
        let members = sqlx::query_scalar!(
            r#"UPDATE couple_members SET left_at = $2, partner_nickname = NULL
               WHERE couple_id = $1 AND left_at IS NULL
               RETURNING user_id"#,
            couple_id,
            now,
        )
        .fetch_all(&mut *tx)
        .await
        .map_err(database)?;
        // Both get "refresh"; a pending "update" no longer applies (P25).
        sqlx::query!(
            r#"INSERT INTO note_prompts (user_id, kind, created_at)
               SELECT t.user_id, 'refresh', $2 FROM unnest($1::uuid[]) AS t (user_id)
               ON CONFLICT (user_id, kind) DO NOTHING"#,
            &members[..],
            now,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        sqlx::query!(
            "DELETE FROM note_prompts WHERE user_id = ANY($1) AND kind = 'update'",
            &members[..],
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        // Lock order: couples → date_plans (DECISIONS P41, #27). The couple
        // row was locked above; the date plans module's error is boxed as a
        // storage error, whose `Debug` prints only the `Display` chain.
        let cancelled =
            date_plans::infrastructure::cancel_upcoming_for_couple_in_tx(&mut tx, couple_id, now)
                .await
                .map_err(|error| CoupleRepoError::Database(Box::new(error)))?;
        // Lock order: couples → date_plans → gift_* (P62). Both members'
        // occasion states (budgets, reminders, the gift being shown) belong
        // to the old partner; the chosen-gift history stays until "refresh
        // notes".
        gifts::infrastructure::delete_occasions_for_users_in_tx(&mut tx, &members)
            .await
            .map_err(|error| CoupleRepoError::Database(Box::new(error)))?;
        tx.commit().await.map_err(database)?;
        Ok(Some(cancelled))
    }

    async fn list_prompts(&self, user_id: Uuid) -> Result<Vec<NotePromptKind>, CoupleRepoError> {
        let kinds = sqlx::query_scalar!(
            r#"SELECT kind FROM note_prompts WHERE user_id = $1
               ORDER BY CASE kind WHEN 'refresh' THEN 0 ELSE 1 END"#,
            user_id,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;
        kinds
            .iter()
            .map(|kind| kind.parse::<NotePromptKind>().map_err(corrupt))
            .collect()
    }

    async fn delete_prompt(
        &self,
        user_id: Uuid,
        kind: NotePromptKind,
    ) -> Result<bool, CoupleRepoError> {
        let deleted = sqlx::query!(
            "DELETE FROM note_prompts WHERE user_id = $1 AND kind = $2",
            user_id,
            kind.as_str(),
        )
        .execute(&self.pool)
        .await
        .map_err(database)?;
        Ok(deleted.rows_affected() > 0)
    }

    async fn refresh_notes(&self, user_id: Uuid) -> Result<bool, CoupleRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        let refreshed = refresh_notes_in_tx(&mut tx, user_id).await?;
        tx.commit().await.map_err(database)?;
        Ok(refreshed)
    }

    async fn partner_of(&self, user_id: Uuid) -> Result<Option<(Uuid, Uuid)>, CoupleRepoError> {
        let row = sqlx::query!(
            r#"SELECT me.couple_id, p.user_id AS partner_id
               FROM couple_members me
               JOIN couple_members p ON p.couple_id = me.couple_id AND p.user_id <> me.user_id
               WHERE me.user_id = $1 AND me.left_at IS NULL"#,
            user_id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database)?;
        Ok(row.map(|r| (r.couple_id, r.partner_id)))
    }
}

/// The unique index or constraint a database error violated, if any.
fn violated_constraint(error: &sqlx::Error) -> Option<&str> {
    error.as_database_error().and_then(|db| db.constraint())
}

fn database(error: sqlx::Error) -> CoupleRepoError {
    CoupleRepoError::Database(Box::new(error))
}

/// A stored value that the domain rejects. Only possible if the tables were
/// changed outside the migrations; reported as a storage error.
fn corrupt(error: impl std::error::Error + Send + Sync + 'static) -> CoupleRepoError {
    CoupleRepoError::Database(Box::new(error))
}

fn corrupt_msg(message: &'static str) -> CoupleRepoError {
    CoupleRepoError::Database(message.into())
}
