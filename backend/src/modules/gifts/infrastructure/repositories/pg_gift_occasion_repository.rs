//! PostgreSQL implementation of `GiftOccasionRepository`. All request-time
//! SQL for the `gift_occasions` and `gift_history` tables lives here; the
//! deletes that other transactions and the sweep run are in `cleanup.rs`.
//!
//! Every write is one transaction: [`insert_and_lock`] first checks, under
//! `users` and `couples` row locks, that the user's couple is still the one
//! the request was built for ([`lock_couple`]), then makes sure the row of
//! `(user_id, occasion_key)` exists and locks it; the write runs under that
//! lock, so two requests of one user for one occasion run one after the
//! other. Lock order: `users` → `couples`/`couple_members` → `date_plans` →
//! `date_plan_*` → `gift_*` (P62); the insert takes only key-share locks on
//! the `users` and `date_plans` rows it references.
//!
//! Logs never hold an occasion key, a date, a budget or a gift key (P63):
//! a stored value that cannot be read is reported by user or row id only.

use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::modules::gifts::domain::{
    GiftAnswer, GiftKey, GiftOccasionRepoError, GiftOccasionRepository, MAX_SHOWN, OccasionKey,
    OccasionKind, OccasionState, ReminderStage,
};

/// Highest stored `next_window`: all three windows used (P51).
const LAST_NEXT_WINDOW: u8 = 3;

#[derive(Debug, Clone)]
pub struct PgGiftOccasionRepository {
    pool: PgPool,
}

impl PgGiftOccasionRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// The `occasion_on` and `plan_id` columns of a key: a calendar or casual
/// occasion has its date, a plan occasion its plan id (the table's CHECK).
fn key_columns(key: &OccasionKey) -> (Option<NaiveDate>, Option<Uuid>) {
    match key.kind() {
        OccasionKind::Plan(plan_id) => (None, Some(plan_id)),
        _ => (key.date(), None),
    }
}

/// The columns a write needs from the locked row.
struct LockedRow {
    shown_keys: Vec<String>,
    current_key: Option<String>,
}

/// Checks that `user_id`'s current couple is `expected` (`None`: single),
/// and keeps it so until the transaction ends. `CoupleChanged` otherwise.
///
/// Lock order: `users` → `couples` (P62). `users … FOR SHARE` waits for a
/// link (`redeem` locks both users' rows `FOR NO KEY UPDATE`, then deletes
/// their occasion states, DECISIONS #60) and keeps one from starting;
/// `couples … FOR SHARE` does the same with an unlink (`UPDATE couples SET
/// unlinked_at`, then the delete of P62). So a write either commits before
/// the link or unlink, whose delete then removes its row, or runs after it
/// and sees the new couple here. After waiting for an unlink, the row lock
/// re-checks `unlinked_at IS NULL` on the updated couple row, so the ended
/// couple is not returned.
async fn lock_couple(
    conn: &mut PgConnection,
    user_id: Uuid,
    expected: Option<Uuid>,
) -> Result<(), GiftOccasionRepoError> {
    sqlx::query_scalar!("SELECT id FROM users WHERE id = $1 FOR SHARE", user_id)
        .fetch_optional(&mut *conn)
        .await
        .map_err(database)?;
    let current = sqlx::query_scalar!(
        r#"SELECT c.id FROM couple_members m
           JOIN couples c ON c.id = m.couple_id
           WHERE m.user_id = $1 AND m.left_at IS NULL AND c.unlinked_at IS NULL
           FOR SHARE OF c"#,
        user_id,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(database)?;
    if current == expected {
        Ok(())
    } else {
        Err(GiftOccasionRepoError::CoupleChanged)
    }
}

/// Checks the couple ([`lock_couple`]), then inserts the row of
/// `(user_id, key)` if missing and locks it until the transaction ends. A
/// concurrent insert of the same row waits for the first transaction and
/// then finds the row. The hourly sweep can still delete an existing row
/// between the insert (which then did nothing) and the lock; the lock then
/// finds no row, so the pair runs a second time and the row is created
/// again.
async fn insert_and_lock(
    conn: &mut PgConnection,
    user_id: Uuid,
    couple_id: Option<Uuid>,
    key: &OccasionKey,
) -> Result<LockedRow, GiftOccasionRepoError> {
    lock_couple(conn, user_id, couple_id).await?;
    let stored_key = key.to_string();
    let (occasion_on, plan_id) = key_columns(key);
    for _ in 0..2 {
        if let Some(row) =
            try_insert_and_lock(conn, user_id, &stored_key, occasion_on, plan_id).await?
        {
            return Ok(row);
        }
    }
    Err(storage_msg("occasion state deleted twice while locking it"))
}

async fn try_insert_and_lock(
    conn: &mut PgConnection,
    user_id: Uuid,
    stored_key: &str,
    occasion_on: Option<NaiveDate>,
    plan_id: Option<Uuid>,
) -> Result<Option<LockedRow>, GiftOccasionRepoError> {
    sqlx::query!(
        r#"INSERT INTO gift_occasions (user_id, occasion_key, occasion_on, plan_id)
           VALUES ($1, $2, $3, $4)
           ON CONFLICT DO NOTHING"#,
        user_id,
        stored_key,
        occasion_on,
        plan_id,
    )
    .execute(&mut *conn)
    .await
    .map_err(database)?;
    sqlx::query_as!(
        LockedRow,
        r#"SELECT shown_keys, current_key FROM gift_occasions
           WHERE user_id = $1 AND occasion_key = $2
           FOR UPDATE"#,
        user_id,
        stored_key,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(database)
}

/// Database shape of a state row; mapped to the domain `OccasionState`.
struct StateRow {
    occasion_key: String,
    budget_vnd: Option<i64>,
    early_shown: bool,
    late_shown: bool,
    dismissed: bool,
    answer: Option<String>,
    next_window: i16,
    last_appearance_on: Option<NaiveDate>,
    shown_keys: Vec<String>,
    current_key: Option<String>,
}

impl StateRow {
    fn into_state(
        self,
        user_id: Uuid,
        key: OccasionKey,
    ) -> Result<OccasionState, GiftOccasionRepoError> {
        let answer = self
            .answer
            .as_deref()
            .map(str::parse::<GiftAnswer>)
            .transpose()
            .map_err(corrupt)?;
        let next_window = u8::try_from(self.next_window)
            .ok()
            .filter(|window| *window <= LAST_NEXT_WINDOW)
            .ok_or_else(|| storage_msg("stored next window out of range"))?;
        let stored_count = self.shown_keys.len();
        let shown_keys: Vec<GiftKey> = self
            .shown_keys
            .iter()
            .filter_map(|stored| GiftKey::from_stored(stored))
            .collect();
        let current_key = self.current_key.as_deref().map(GiftKey::from_stored);
        let skipped =
            stored_count - shown_keys.len() + usize::from(matches!(current_key, Some(None)));
        if skipped > 0 {
            // A row changed outside the API: the unreadable keys are left
            // out (a gift may be shown again) and logged by count only.
            tracing::warn!(
                %user_id,
                skipped,
                "skipping stored gift keys of an occasion state that cannot be read"
            );
        }
        Ok(OccasionState {
            key,
            budget_vnd: self.budget_vnd,
            early_shown: self.early_shown,
            late_shown: self.late_shown,
            dismissed: self.dismissed,
            answer,
            next_window,
            last_appearance_on: self.last_appearance_on,
            shown_keys,
            current_key: current_key.flatten(),
        })
    }
}

impl GiftOccasionRepository for PgGiftOccasionRepository {
    async fn state(
        &self,
        user_id: Uuid,
        keys: &[OccasionKey],
    ) -> Result<Vec<OccasionState>, GiftOccasionRepoError> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        let stored_keys: Vec<String> = keys.iter().map(OccasionKey::to_string).collect();
        let rows = sqlx::query_as!(
            StateRow,
            r#"SELECT occasion_key, budget_vnd,
                      early_shown_at IS NOT NULL AS "early_shown!",
                      late_shown_at IS NOT NULL AS "late_shown!",
                      dismissed_at IS NOT NULL AS "dismissed!",
                      answer, next_window, last_appearance_on, shown_keys, current_key
               FROM gift_occasions
               WHERE user_id = $1 AND occasion_key = ANY($2)"#,
            user_id,
            &stored_keys[..],
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;
        // In the order of `keys`, each key once; the keys come from the
        // caller, so no stored key is parsed.
        let mut by_key: HashMap<String, StateRow> = rows
            .into_iter()
            .map(|row| (row.occasion_key.clone(), row))
            .collect();
        keys.iter()
            .zip(&stored_keys)
            .filter_map(|(key, stored)| by_key.remove(stored).map(|row| (*key, row)))
            .map(|(key, row)| row.into_state(user_id, key))
            .collect()
    }

    async fn mark_reminder(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        stage: ReminderStage,
        now: DateTime<Utc>,
    ) -> Result<bool, GiftOccasionRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        insert_and_lock(&mut tx, user_id, couple_id, key).await?;
        let stored_key = key.to_string();
        let marked = match stage {
            ReminderStage::Early => sqlx::query!(
                r#"UPDATE gift_occasions SET early_shown_at = $3
                   WHERE user_id = $1 AND occasion_key = $2 AND early_shown_at IS NULL"#,
                user_id,
                stored_key,
                now,
            )
            .execute(&mut *tx)
            .await
            .map_err(database)?,
            ReminderStage::Late => sqlx::query!(
                r#"UPDATE gift_occasions SET late_shown_at = $3
                   WHERE user_id = $1 AND occasion_key = $2 AND late_shown_at IS NULL"#,
                user_id,
                stored_key,
                now,
            )
            .execute(&mut *tx)
            .await
            .map_err(database)?,
        };
        tx.commit().await.map_err(database)?;
        Ok(marked.rows_affected() > 0)
    }

    async fn record_appearance(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        window_index: u8,
        today: NaiveDate,
    ) -> Result<bool, GiftOccasionRepoError> {
        let Some(next_window) = window_index
            .checked_add(1)
            .filter(|next| *next <= LAST_NEXT_WINDOW)
        else {
            return Err(storage_msg("appearance window index out of range"));
        };
        let mut tx = self.pool.begin().await.map_err(database)?;
        insert_and_lock(&mut tx, user_id, couple_id, key).await?;
        // `answer IS NULL`: a plan occasion only ever gets "chosen", "self"
        // or "none", which all end the suggestions; "ready" is for calendar
        // occasions only (Task 6 refuses it for a plan).
        let recorded = sqlx::query!(
            r#"UPDATE gift_occasions SET next_window = $4, last_appearance_on = $5
               WHERE user_id = $1 AND occasion_key = $2
                 AND next_window <= $3
                 AND (last_appearance_on IS NULL OR last_appearance_on < $5)
                 AND answer IS NULL"#,
            user_id,
            key.to_string(),
            i16::from(window_index),
            i16::from(next_window),
            today,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        tx.commit().await.map_err(database)?;
        Ok(recorded.rows_affected() > 0)
    }

    async fn set_budget(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        amount_vnd: Option<i64>,
    ) -> Result<(), GiftOccasionRepoError> {
        if matches!(key.kind(), OccasionKind::Plan(_)) {
            return Err(storage_msg(
                "a plan occasion keeps its budget in date_plan_gift_budgets",
            ));
        }
        let mut tx = self.pool.begin().await.map_err(database)?;
        insert_and_lock(&mut tx, user_id, couple_id, key).await?;
        sqlx::query!(
            r#"UPDATE gift_occasions SET budget_vnd = $3
               WHERE user_id = $1 AND occasion_key = $2"#,
            user_id,
            key.to_string(),
            amount_vnd,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        tx.commit().await.map_err(database)
    }

    async fn show(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        gift_key: &GiftKey,
        restart: bool,
    ) -> Result<bool, GiftOccasionRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        let locked = insert_and_lock(&mut tx, user_id, couple_id, key).await?;
        // A stored string that cannot be read is dropped, as `state()`
        // leaves it out: the caller's count of shown gifts stays right.
        let mut shown: Vec<String> = if restart {
            Vec::new()
        } else {
            locked
                .shown_keys
                .into_iter()
                .filter(|stored| GiftKey::from_stored(stored).is_some())
                .collect()
        };
        // Compared as gift keys: stored strings of one key can differ in
        // case.
        let already_shown = shown
            .iter()
            .any(|stored| GiftKey::from_stored(stored).as_ref() == Some(gift_key));
        if !already_shown {
            if shown.len() >= MAX_SHOWN {
                // Another tab filled the round after the caller read it.
                // Dropping `tx` rolls back.
                return Ok(false);
            }
            shown.push(gift_key.as_stored());
        }
        sqlx::query!(
            r#"UPDATE gift_occasions SET shown_keys = $3, current_key = $4
               WHERE user_id = $1 AND occasion_key = $2"#,
            user_id,
            key.to_string(),
            &shown[..],
            gift_key.as_stored(),
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        tx.commit().await.map_err(database)?;
        Ok(true)
    }

    async fn clear_round(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
    ) -> Result<(), GiftOccasionRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        insert_and_lock(&mut tx, user_id, couple_id, key).await?;
        sqlx::query!(
            r#"UPDATE gift_occasions SET shown_keys = '{}', current_key = NULL
               WHERE user_id = $1 AND occasion_key = $2"#,
            user_id,
            key.to_string(),
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        tx.commit().await.map_err(database)
    }

    async fn dismiss(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        now: DateTime<Utc>,
    ) -> Result<(), GiftOccasionRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        insert_and_lock(&mut tx, user_id, couple_id, key).await?;
        sqlx::query!(
            r#"UPDATE gift_occasions SET dismissed_at = COALESCE(dismissed_at, $3)
               WHERE user_id = $1 AND occasion_key = $2"#,
            user_id,
            key.to_string(),
            now,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        tx.commit().await.map_err(database)
    }

    async fn answer(
        &self,
        user_id: Uuid,
        couple_id: Option<Uuid>,
        key: &OccasionKey,
        same_evening: &[OccasionKey],
        answer: GiftAnswer,
        now: DateTime<Utc>,
    ) -> Result<(), GiftOccasionRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        let locked = insert_and_lock(&mut tx, user_id, couple_id, key).await?;
        let stored_key = key.to_string();
        if answer == GiftAnswer::Ready {
            // "Sẵn sàng rồi" answers a reminder: it never replaces an answer
            // given to a suggestion, so a chosen gift stays chosen.
            sqlx::query!(
                r#"UPDATE gift_occasions SET answer = $3, answered_at = $4
                   WHERE user_id = $1 AND occasion_key = $2 AND answer IS NULL"#,
                user_id,
                stored_key,
                answer.as_str(),
                now,
            )
            .execute(&mut *tx)
            .await
            .map_err(database)?;
            return tx.commit().await.map_err(database);
        }
        // A new answer replaces the earlier one (P52), so a gift chosen
        // earlier for this occasion (under any of its keys, P49), in this
        // couple, is no longer chosen.
        let replaced: Vec<String> = std::iter::once(key)
            .chain(same_evening)
            .map(OccasionKey::to_string)
            .collect();
        sqlx::query!(
            r#"DELETE FROM gift_history
               WHERE giver_id = $1 AND couple_id IS NOT DISTINCT FROM $2
                 AND occasion_key = ANY($3)"#,
            user_id,
            couple_id,
            &replaced[..],
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        if answer == GiftAnswer::Chosen {
            // Dropping `tx` rolls back, so a refused "chosen" leaves no row.
            let current = locked.current_key.ok_or(GiftOccasionRepoError::NoCurrent)?;
            let current = GiftKey::from_stored(&current)
                .ok_or_else(|| storage_msg("stored current gift key cannot be read"))?;
            sqlx::query!(
                r#"INSERT INTO gift_history (giver_id, couple_id, gift_key, occasion_key, chosen_at)
                   VALUES ($1, $2, $3, $4, $5)"#,
                user_id,
                couple_id,
                current.as_stored(),
                stored_key,
                now,
            )
            .execute(&mut *tx)
            .await
            .map_err(database)?;
        }
        sqlx::query!(
            r#"UPDATE gift_occasions SET answer = $3, answered_at = $4
               WHERE user_id = $1 AND occasion_key = $2"#,
            user_id,
            stored_key,
            answer.as_str(),
            now,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        tx.commit().await.map_err(database)
    }

    async fn chosen_before(
        &self,
        giver_id: Uuid,
        couple_id: Option<Uuid>,
        except: &[OccasionKey],
    ) -> Result<BTreeSet<GiftKey>, GiftOccasionRepoError> {
        let except: Vec<String> = except.iter().map(OccasionKey::to_string).collect();
        let rows = sqlx::query!(
            r#"SELECT id, gift_key FROM gift_history
               WHERE giver_id = $1 AND couple_id IS NOT DISTINCT FROM $2
                 AND occasion_key <> ALL($3)"#,
            giver_id,
            couple_id,
            &except[..],
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;
        // One bad row must not take gift selection down: it is skipped and
        // logged by row id only (no gift key), like `PgGiftIdeaRepository::
        // visible`.
        let chosen = rows
            .into_iter()
            .filter_map(|row| {
                let key = GiftKey::from_stored(&row.gift_key);
                if key.is_none() {
                    tracing::warn!(
                        gift_history_id = %row.id,
                        "skipping a stored chosen gift whose key cannot be read"
                    );
                }
                key
            })
            .collect();
        Ok(chosen)
    }
}

pub(crate) fn database(error: sqlx::Error) -> GiftOccasionRepoError {
    GiftOccasionRepoError::Database(Box::new(error))
}

/// A stored value that the domain rejects. Only possible if the table was
/// changed outside the API; reported as a storage error.
fn corrupt(error: impl std::error::Error + Send + Sync + 'static) -> GiftOccasionRepoError {
    GiftOccasionRepoError::Database(Box::new(error))
}

/// A storage error with a fixed message: a stored value the domain rejects,
/// or a request the table forbids (a caller bug, refused before any query).
fn storage_msg(message: &'static str) -> GiftOccasionRepoError {
    GiftOccasionRepoError::Database(message.into())
}
