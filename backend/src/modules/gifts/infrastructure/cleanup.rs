//! Deletes of occasion states and chosen-gift history that run outside the
//! gift requests (P62): inside the "refresh notes" and unlink transactions
//! of `couples`, and in the hourly sweep of old occasion states (a second
//! background task next to the location sweep, extending DECISIONS #39; it
//! never creates a reminder). Logs only counts, never keys, dates or gift
//! keys (P63).

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Days, Utc};
use sqlx::{PgConnection, PgPool};
use tokio::time::MissedTickBehavior;
use uuid::Uuid;

use super::repositories::pg_gift_occasion_repository::database;
use crate::modules::gifts::domain::GiftOccasionRepoError;
use crate::shared::clock::Clock;
use crate::shared::time::vn_today;

/// How often the occasion sweep runs (P62, like the location sweep).
pub const OCCASION_SWEEP_PERIOD: Duration = Duration::from_secs(60 * 60);

/// How long an occasion state is kept after its day (or its plan's start).
const KEEP_DAYS: u64 = 30;

/// The "refresh notes" step of `gifts` (P62), run by `couples::
/// refresh_notes_in_tx` after it deleted the user's notes and wishes, only
/// when the "refresh" prompt was pending. Deletes the history of every
/// couple the user has left (every giver of those couples: spec §6.2 "the
/// old couple's history") and the user's own history from unlinked time.
/// Never the active couple's history: the prompt can still be pending after
/// the user linked again. Of the user's `gift_occasions`, deletes the
/// birthday ones only: their key holds the date of the birthday note that
/// was just deleted "forever" (DECISIONS #63). The other states stay:
/// unlinking already deleted the older ones. A gift request that read the
/// birthday before this transaction can still write its state after it; the
/// hourly sweep deletes that row 30 days past the day. Returns the number
/// of rows deleted.
pub async fn delete_for_refresh_in_tx(
    conn: &mut PgConnection,
    user_id: Uuid,
) -> Result<u64, GiftOccasionRepoError> {
    // Lock order: users → couples/couple_members → date_plans → date_plan_*
    // → gift_* (P62). Runs last in the refresh transaction, after its
    // `note_prompts`, `partner_notes` and `wishes` deletes; only reads
    // `couple_members`. Occasion rows before history rows, as a gift answer
    // locks them.
    let birthdays = sqlx::query!(
        "DELETE FROM gift_occasions WHERE user_id = $1 AND occasion_key LIKE 'birthday-%'",
        user_id,
    )
    .execute(&mut *conn)
    .await
    .map_err(database)?;
    let history = sqlx::query!(
        r#"DELETE FROM gift_history
           WHERE couple_id IN (
                   SELECT couple_id FROM couple_members
                   WHERE user_id = $1 AND left_at IS NOT NULL)
              OR (giver_id = $1 AND couple_id IS NULL)"#,
        user_id,
    )
    .execute(&mut *conn)
    .await
    .map_err(database)?;
    Ok(birthdays.rows_affected() + history.rows_affected())
}

/// The unlink step (P62) and the link step (DECISIONS #60) of `gifts`:
/// deletes every occasion state of these users (both members of the
/// couple), since budgets, reminders and the gift being shown belong to the
/// time before. Keeps `gift_history`: it is only read for the same couple,
/// and "refresh notes" deletes it. Returns the number of rows deleted.
pub async fn delete_occasions_for_users_in_tx(
    conn: &mut PgConnection,
    user_ids: &[Uuid],
) -> Result<u64, GiftOccasionRepoError> {
    // Lock order: users → couples/couple_members → date_plans → date_plan_*
    // → gift_* (P62). Runs last in the unlink transaction (after the couple
    // row lock and the cancellation of the couple's upcoming plans) and in
    // the link transaction (after both users' rows are locked). A gift
    // write holds `users … FOR SHARE` and `couples … FOR SHARE` before any
    // gift row, so it either finished before those locks were taken (and
    // its row is deleted here) or waits for this transaction and then finds
    // the couple changed.
    let deleted = sqlx::query!(
        "DELETE FROM gift_occasions WHERE user_id = ANY($1)",
        user_ids,
    )
    .execute(&mut *conn)
    .await
    .map_err(database)?;
    Ok(deleted.rows_affected())
}

/// Deletes occasion states over 30 days old (P62): a calendar or casual
/// occasion whose day is more than 30 days before today in Vietnam, or a
/// plan occasion whose plan started more than 30 days before `now`. Exactly
/// 30 days old is kept. Returns the number of rows deleted.
pub async fn delete_stale_occasions(
    pool: &PgPool,
    now: DateTime<Utc>,
) -> Result<u64, GiftOccasionRepoError> {
    // Lock order: users → couples/couple_members → date_plans → date_plan_*
    // → gift_* (P62). Takes no lock on `date_plans` (a plain join) and locks
    // only `gift_occasions` rows, in key order, skipping rows a request or
    // an unlink holds (an unlink deletes them; otherwise the next sweep
    // does). So it
    // never waits for a user's request and cannot deadlock with one.
    let oldest_day = vn_today(now)
        .checked_sub_days(Days::new(KEEP_DAYS))
        .ok_or_else(|| GiftOccasionRepoError::Database("sweep date out of range".into()))?;
    let oldest_start = now
        .checked_sub_days(Days::new(KEEP_DAYS))
        .ok_or_else(|| GiftOccasionRepoError::Database("sweep time out of range".into()))?;
    let deleted = sqlx::query!(
        r#"DELETE FROM gift_occasions
           WHERE (user_id, occasion_key) IN (
               SELECT g.user_id, g.occasion_key
               FROM gift_occasions g
               LEFT JOIN date_plans p ON p.id = g.plan_id
               WHERE g.occasion_on < $1 OR p.starts_at < $2
               ORDER BY g.user_id, g.occasion_key
               FOR UPDATE OF g SKIP LOCKED
           )"#,
        oldest_day,
        oldest_start,
    )
    .execute(pool)
    .await
    .map_err(database)?;
    Ok(deleted.rows_affected())
}

/// Runs `delete_stale_occasions(now)` at once and then every `period`,
/// until `shutdown` resolves. Same loop as `run_location_sweep`: a failed
/// sweep is logged and the next tick tries again, and a sweep already
/// running when `shutdown` resolves is finished first (one short `DELETE`).
/// Logs only counts.
pub async fn run_occasion_sweep(
    pool: PgPool,
    clock: Arc<dyn Clock>,
    period: Duration,
    shutdown: impl Future<Output = ()> + Send,
) {
    // Lock order: see `delete_stale_occasions` (P62); one statement per
    // tick, in its own transaction.
    let mut ticks = tokio::time::interval(period);
    // After a long stall (a suspended laptop), sweep once, not once per
    // missed hour.
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            biased;
            () = &mut shutdown => break,
            // The first tick completes immediately.
            _ = ticks.tick() => {}
        }
        match delete_stale_occasions(&pool, clock.now()).await {
            Ok(0) => tracing::debug!("occasion sweep: nothing to delete"),
            Ok(deleted) => tracing::info!(deleted, "occasion sweep deleted old occasion states"),
            Err(error) => {
                tracing::error!(?error, "occasion sweep failed; retrying at the next tick")
            }
        }
    }
    tracing::info!("occasion sweep stopped");
}
