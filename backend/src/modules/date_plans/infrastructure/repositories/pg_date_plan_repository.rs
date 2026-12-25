//! PostgreSQL implementation of `DatePlanRepository`. All SQL for the
//! `date_plans`, `date_plan_gift_budgets`, `date_plan_locations`,
//! `date_plan_items` and `date_plan_picks` tables lives here.
//!
//! **Visibility** (P31) is part of the SQL of every lookup by plan id:
//!
//! ```sql
//! WHERE p.id = $1 AND (
//!   (p.mode = 'surprise' AND p.creator_id = $2)
//!   OR (p.mode = 'together' AND EXISTS (
//!       SELECT 1 FROM couple_members m WHERE m.couple_id = p.couple_id AND m.user_id = $2)))
//! ```
//!
//! and the domain rule `visibility` is applied again to the row.
//!
//! **Lock order** (P41, extends DECISIONS #27): `users` → `couples` /
//! `couple_members` → `date_plans` → `date_plan_*` rows. Every write on a
//! plan first reads the plan's `couple_id` without a lock (it never
//! changes), then takes `couples ... FOR SHARE`, then `date_plans ... FOR
//! UPDATE`, and only then touches the `date_plan_*` tables. An unlink
//! updates `couples` before `date_plans` (`cancel_upcoming_for_couple_in_tx`,
//! run inside the couples unlink transaction), so the two cannot deadlock,
//! and no pick can be confirmed after the couple has ended. The
//! plan's row lock also serialises the chat sequence numbers and the "one
//! pending pick" check; the partial unique index `uq_date_plan_picks_pending`
//! is the last line of defence.

use chrono::{DateTime, SubsecRound, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::modules::date_plans::domain::{
    Budget, CancelOutcome, CancelReason, ChatItem, ConfirmedPlace, CustomPlace, DatePlan,
    DatePlanRepoError, DatePlanRepository, GiftPlan, ItemContent, ItemKind, ListScope,
    LocationFlags, LocationSource, MAX_ITEMS_PER_PLAN, Mode, NewDatePlan, Phase, Pick, PickStatus,
    PlanChanges, PlanListEntry, PlanLocation, PlanStatus, SystemEvent, UpdateOutcome, UserLocation,
    Viewer, viewer_of, visibility,
};
use crate::modules::places::domain::GeoPoint;
use crate::shared::pagination::Page;

/// At most one pending pick per plan (P36).
const UQ_PICKS_PENDING: &str = "uq_date_plan_picks_pending";

#[derive(Debug, Clone)]
pub struct PgDatePlanRepository {
    pool: PgPool,
}

impl PgDatePlanRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Database shape of a plan; mapped to `DatePlan` explicitly.
struct PlanRow {
    id: Uuid,
    creator_id: Uuid,
    couple_id: Option<Uuid>,
    mode: String,
    starts_at: DateTime<Utc>,
    outing_budget_vnd: i64,
    partner_area: Option<String>,
    status: String,
    cancel_reason: Option<String>,
    confirmed_item_id: Option<Uuid>,
}

impl TryFrom<PlanRow> for DatePlan {
    type Error = DatePlanRepoError;

    fn try_from(row: PlanRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: row.id,
            creator_id: row.creator_id,
            couple_id: row.couple_id,
            mode: row.mode.parse::<Mode>().map_err(corrupt)?,
            starts_at: row.starts_at,
            outing_budget_vnd: row.outing_budget_vnd,
            partner_area: row.partner_area,
            status: row.status.parse::<PlanStatus>().map_err(corrupt)?,
            cancel_reason: row
                .cancel_reason
                .map(|reason| reason.parse::<CancelReason>())
                .transpose()
                .map_err(corrupt)?,
            confirmed_item_id: row.confirmed_item_id,
        })
    }
}

/// Database shape of a chat line.
struct ItemRow {
    id: Uuid,
    plan_id: Uuid,
    seq: i32,
    kind: String,
    author_id: Option<Uuid>,
    place_id: Option<Uuid>,
    custom_name: Option<String>,
    custom_address: Option<String>,
    quick_code: Option<String>,
    system_code: Option<String>,
    created_at: DateTime<Utc>,
}

impl TryFrom<ItemRow> for ChatItem {
    type Error = DatePlanRepoError;

    fn try_from(row: ItemRow) -> Result<Self, Self::Error> {
        let kind = row.kind.parse::<ItemKind>().map_err(corrupt)?;
        let content = match (
            kind,
            row.place_id,
            row.custom_name,
            row.custom_address,
            row.quick_code,
            row.system_code,
        ) {
            (ItemKind::Place, Some(place_id), None, None, None, None) => {
                ItemContent::Place(place_id)
            }
            // Trusted as stored (the CHECKs hold the lengths): a later change
            // of the cleaning rules must not break reading old lines.
            (ItemKind::Place, None, Some(name), Some(address), None, None) => {
                ItemContent::Custom(CustomPlace::from_stored(name, address))
            }
            (ItemKind::QuickReply, None, None, None, Some(code), None) => {
                ItemContent::QuickReply(code.parse().map_err(corrupt)?)
            }
            (ItemKind::System, None, None, None, None, Some(code)) => {
                ItemContent::System(code.parse().map_err(corrupt)?)
            }
            _ => return Err(corrupt_msg("stored chat item has an invalid shape")),
        };
        Ok(Self {
            id: row.id,
            plan_id: row.plan_id,
            seq: row.seq,
            author_id: row.author_id,
            content,
            created_at: row.created_at,
        })
    }
}

/// Database shape of a pick.
struct PickRow {
    id: Uuid,
    plan_id: Uuid,
    item_id: Uuid,
    proposer_id: Uuid,
    status: String,
    created_at: DateTime<Utc>,
    resolved_at: Option<DateTime<Utc>>,
}

impl TryFrom<PickRow> for Pick {
    type Error = DatePlanRepoError;

    fn try_from(row: PickRow) -> Result<Self, Self::Error> {
        Ok(Self {
            id: row.id,
            plan_id: row.plan_id,
            item_id: row.item_id,
            proposer_id: row.proposer_id,
            status: row.status.parse::<PickStatus>().map_err(corrupt)?,
            created_at: row.created_at,
            resolved_at: row.resolved_at,
        })
    }
}

/// The columns of one chat line, as written.
struct ItemColumns<'a> {
    kind: &'static str,
    place_id: Option<Uuid>,
    custom_name: Option<&'a str>,
    custom_address: Option<&'a str>,
    quick_code: Option<&'static str>,
    system_code: Option<&'static str>,
}

impl<'a> ItemColumns<'a> {
    fn of(content: &'a ItemContent) -> Self {
        let mut columns = Self {
            kind: content.kind().as_str(),
            place_id: None,
            custom_name: None,
            custom_address: None,
            quick_code: None,
            system_code: None,
        };
        match content {
            ItemContent::Place(place_id) => columns.place_id = Some(*place_id),
            ItemContent::Custom(place) => {
                columns.custom_name = Some(place.name());
                columns.custom_address = Some(place.address());
            }
            ItemContent::QuickReply(reply) => columns.quick_code = Some(reply.as_str()),
            ItemContent::System(event) => columns.system_code = Some(event.as_str()),
        }
        columns
    }
}

/// A plan locked for a write by a user who may see it.
struct Locked {
    plan: DatePlan,
    /// The plan's couple is still linked (`false` without a couple).
    couple_alive: bool,
}

/// Locks plan `plan_id` for a write by `user_id`, in the lock order of the
/// module doc: `NotFound` when the user may not see it.
async fn lock_visible(
    conn: &mut PgConnection,
    plan_id: Uuid,
    user_id: Uuid,
) -> Result<Locked, DatePlanRepoError> {
    // `couple_id` never changes, so it is read before any lock.
    let found = sqlx::query!(
        r#"SELECT p.couple_id FROM date_plans p
           WHERE p.id = $1 AND (
             (p.mode = 'surprise' AND p.creator_id = $2)
             OR (p.mode = 'together' AND EXISTS (
                 SELECT 1 FROM couple_members m
                 WHERE m.couple_id = p.couple_id AND m.user_id = $2)))"#,
        plan_id,
        user_id,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(database)?
    .ok_or(DatePlanRepoError::NotFound)?;

    // Lock order: couples → date_plans (DECISIONS P41, #27). `FOR SHARE`
    // waits for an unlink in progress and blocks one from starting.
    let couple_alive = match found.couple_id {
        Some(couple_id) => sqlx::query_scalar!(
            r#"SELECT unlinked_at IS NULL AS "alive!" FROM couples WHERE id = $1 FOR SHARE"#,
            couple_id,
        )
        .fetch_one(&mut *conn)
        .await
        .map_err(database)?,
        None => false,
    };

    let row = sqlx::query_as!(
        PlanRow,
        r#"SELECT id, creator_id, couple_id, mode, starts_at, outing_budget_vnd,
                  partner_area, status, cancel_reason, confirmed_item_id
           FROM date_plans WHERE id = $1 FOR UPDATE"#,
        plan_id,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(database)?
    .ok_or(DatePlanRepoError::NotFound)?;
    let plan = DatePlan::try_from(row)?;
    // Membership rows are never deleted, so the check above still holds.
    if visibility(&plan, user_id, true).is_none() {
        return Err(DatePlanRepoError::NotFound);
    }
    Ok(Locked { plan, couple_alive })
}

/// The unlink step of P41, on a transaction the caller controls: cancels
/// every upcoming plan of couple `couple_id` (together plans and the
/// surprise plans created while linked) with `cancel_reason = 'unlinked'`,
/// cancels their pending picks and deletes their locations. Returns the ids
/// of the plans it cancelled, possibly none.
///
/// `couples` calls it inside its unlink transaction, after
/// `UPDATE couples SET unlinked_at`, so the couple row is already locked:
/// every write on a plan of this couple takes `couples ... FOR SHARE` first
/// (`lock_visible`, `create`), so it either finished before the unlink began
/// (and its result is cancelled here) or waits and then finds the couple
/// ended. Surprise plans created while single have no `couple_id` and are
/// never touched. Past plans stay as history.
pub async fn cancel_upcoming_for_couple_in_tx(
    conn: &mut PgConnection,
    couple_id: Uuid,
    now: DateTime<Utc>,
) -> Result<Vec<Uuid>, DatePlanRepoError> {
    // Lock order: couples → date_plans (DECISIONS P41, #27).
    let cancelled = sqlx::query_scalar!(
        r#"UPDATE date_plans
           SET status = 'cancelled', cancel_reason = $3, cancelled_at = $2, updated_at = $2
           WHERE couple_id = $1 AND status = 'active' AND starts_at > $2
           RETURNING id"#,
        couple_id,
        now,
        CancelReason::Unlinked.as_str(),
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(database)?;
    if cancelled.is_empty() {
        return Ok(cancelled);
    }
    // Then the `date_plan_*` rows of those plans.
    sqlx::query!(
        r#"UPDATE date_plan_picks SET status = 'cancelled', resolved_at = $2
           WHERE plan_id = ANY($1) AND status = 'pending'"#,
        &cancelled[..],
        now,
    )
    .execute(&mut *conn)
    .await
    .map_err(database)?;
    // A concurrent location sweep skips rows locked here and never waits,
    // so this cannot deadlock with it (see `delete_stale_locations`).
    sqlx::query!(
        "DELETE FROM date_plan_locations WHERE plan_id = ANY($1)",
        &cancelled[..],
    )
    .execute(&mut *conn)
    .await
    .map_err(database)?;
    Ok(cancelled)
}

/// The point written for `location`: a GPS point is rounded to two
/// decimals again (P33), whatever built it, so an unrounded point can never
/// reach the table. Area centres are public and kept as they are.
fn stored_point(location: &PlanLocation) -> GeoPoint {
    match location.source() {
        LocationSource::Gps => location.point().rounded_2dp(),
        LocationSource::Area => location.point(),
    }
}

/// Writes need an upcoming plan and, for a together plan, a linked couple.
fn require_open(locked: &Locked, now: DateTime<Utc>) -> Result<(), DatePlanRepoError> {
    let couple_ended = locked.plan.mode == Mode::Together && !locked.couple_alive;
    if locked.plan.phase(now) != Phase::Upcoming || couple_ended {
        return Err(DatePlanRepoError::Closed);
    }
    Ok(())
}

/// `PlaceUnavailable` unless catalogue place `place_id` exists and is
/// visible. Reads without a lock: hiding a place a moment later does not
/// undo a card already written (P35 shows it greyed out).
async fn ensure_place_available(
    conn: &mut PgConnection,
    place_id: Uuid,
) -> Result<(), DatePlanRepoError> {
    let visible = sqlx::query_scalar!(
        r#"SELECT hidden_at IS NULL AS "visible!" FROM places WHERE id = $1"#,
        place_id,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(database)?;
    if visible == Some(true) {
        Ok(())
    } else {
        Err(DatePlanRepoError::PlaceUnavailable)
    }
}

/// Checks the place of a place card, if it is a catalogue place.
async fn ensure_content_available(
    conn: &mut PgConnection,
    content: &ItemContent,
) -> Result<(), DatePlanRepoError> {
    match content {
        ItemContent::Place(place_id) => ensure_place_available(conn, *place_id).await,
        _ => Ok(()),
    }
}

/// Adds a line with the next sequence number. Must run under the plan's row
/// lock. With `enforce_cap`, refuses a line beyond `MAX_ITEMS_PER_PLAN`
/// (system lines skip the cap so an edit or an answer is never blocked).
async fn insert_item(
    conn: &mut PgConnection,
    plan_id: Uuid,
    author_id: Uuid,
    content: &ItemContent,
    now: DateTime<Utc>,
    enforce_cap: bool,
) -> Result<ChatItem, DatePlanRepoError> {
    let stats = sqlx::query!(
        r#"SELECT COALESCE(MAX(seq), 0) AS "max_seq!", count(*) AS "count!"
           FROM date_plan_items WHERE plan_id = $1"#,
        plan_id,
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(database)?;
    if enforce_cap && stats.count >= MAX_ITEMS_PER_PLAN {
        return Err(DatePlanRepoError::LimitReached);
    }
    let seq = stats
        .max_seq
        .checked_add(1)
        .ok_or_else(|| corrupt_msg("chat sequence overflow"))?;
    let columns = ItemColumns::of(content);
    let row = sqlx::query_as!(
        ItemRow,
        r#"INSERT INTO date_plan_items
             (plan_id, seq, kind, author_id, place_id, custom_name, custom_address,
              quick_code, system_code, created_at)
           VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
           RETURNING id, plan_id, seq, kind, author_id, place_id, custom_name,
                     custom_address, quick_code, system_code, created_at"#,
        plan_id,
        seq,
        columns.kind,
        author_id,
        columns.place_id,
        columns.custom_name,
        columns.custom_address,
        columns.quick_code,
        columns.system_code,
        now,
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(database)?;
    ChatItem::try_from(row)
}

/// Adds a system line written by `author_id` (P35). Must run under the
/// plan's row lock.
///
/// System lines skip the user-line cap, so repeats are merged instead
/// (DECISIONS #41): when the chat ends with a run of system lines (no user
/// line and no `confirmed` line after it) that already holds a line with
/// this code, that line takes `author_id` and `now` and no line is added.
/// For `time_changed` / `budget_changed` the earlier line may be by either
/// partner, so it shows who changed it last. `pick_declined` /
/// `pick_withdrawn` merge only into a line by the same author: each answers
/// one partner's proposal, so its author must not flip. A run is used, not
/// only the newest line, so a PATCH that changes both time and budget (two
/// lines) is merged too. So between two lines that are not merged (user
/// lines and `confirmed`) there are at most 2 time/budget lines and 4 pick
/// lines. `confirmed` lines are never merged, so every "Chốt kèo!" stays;
/// each needs an accepted proposal, which the `date_plan_chat` limiter
/// bounds. The merged line keeps its place, so its time can be later than
/// the next line's: lines are ordered by `seq`, never by time.
async fn insert_system_item(
    conn: &mut PgConnection,
    plan_id: Uuid,
    author_id: Uuid,
    event: SystemEvent,
    now: DateTime<Utc>,
) -> Result<ChatItem, DatePlanRepoError> {
    if event != SystemEvent::Confirmed {
        let merged = sqlx::query_as!(
            ItemRow,
            r#"UPDATE date_plan_items SET created_at = $4, author_id = $3
               WHERE id = (
                 SELECT i.id FROM date_plan_items i
                 WHERE i.plan_id = $1 AND i.kind = 'system'
                   AND i.system_code = $2
                   AND (i.system_code IN ('time_changed', 'budget_changed')
                        OR i.author_id = $3)
                   AND NOT EXISTS (
                     SELECT 1 FROM date_plan_items j
                     WHERE j.plan_id = $1 AND j.seq > i.seq
                       AND (j.kind <> 'system'
                            OR j.system_code = 'confirmed'))
                 ORDER BY i.seq DESC LIMIT 1)
               RETURNING id, plan_id, seq, kind, author_id, place_id, custom_name,
                         custom_address, quick_code, system_code, created_at"#,
            plan_id,
            event.as_str(),
            author_id,
            now,
        )
        .fetch_optional(&mut *conn)
        .await
        .map_err(database)?;
        if let Some(row) = merged {
            return ChatItem::try_from(row);
        }
    }
    insert_item(
        conn,
        plan_id,
        author_id,
        &ItemContent::System(event),
        now,
        false,
    )
    .await
}

/// The pending pick `pick_id` of plan `plan_id`, locked. Must run under the
/// plan's row lock.
async fn lock_pending_pick(
    conn: &mut PgConnection,
    plan_id: Uuid,
    pick_id: Uuid,
) -> Result<Option<Pick>, DatePlanRepoError> {
    sqlx::query_as!(
        PickRow,
        r#"SELECT id, plan_id, item_id, proposer_id, status, created_at, resolved_at
           FROM date_plan_picks
           WHERE id = $2 AND plan_id = $1 AND status = 'pending'
           FOR UPDATE"#,
        plan_id,
        pick_id,
    )
    .fetch_optional(&mut *conn)
    .await
    .map_err(database)?
    .map(Pick::try_from)
    .transpose()
}

/// Ends pending pick `pick_id` with `status` at `now`.
async fn resolve_pick(
    conn: &mut PgConnection,
    pick_id: Uuid,
    status: PickStatus,
    now: DateTime<Utc>,
) -> Result<Pick, DatePlanRepoError> {
    let row = sqlx::query_as!(
        PickRow,
        r#"UPDATE date_plan_picks SET status = $2, resolved_at = $3
           WHERE id = $1
           RETURNING id, plan_id, item_id, proposer_id, status, created_at, resolved_at"#,
        pick_id,
        status.as_str(),
        now,
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(database)?;
    Pick::try_from(row)
}

/// Points the plan at its confirmed line and returns the updated plan.
async fn set_confirmed_item(
    conn: &mut PgConnection,
    plan_id: Uuid,
    item_id: Uuid,
    now: DateTime<Utc>,
) -> Result<DatePlan, DatePlanRepoError> {
    let row = sqlx::query_as!(
        PlanRow,
        r#"UPDATE date_plans SET confirmed_item_id = $2, updated_at = $3
           WHERE id = $1
           RETURNING id, creator_id, couple_id, mode, starts_at, outing_budget_vnd,
                     partner_area, status, cancel_reason, confirmed_item_id"#,
        plan_id,
        item_id,
        now,
    )
    .fetch_one(&mut *conn)
    .await
    .map_err(database)?;
    DatePlan::try_from(row)
}

impl DatePlanRepository for PgDatePlanRepository {
    async fn create(
        &self,
        plan: &NewDatePlan,
        now: DateTime<Utc>,
    ) -> Result<DatePlan, DatePlanRepoError> {
        if plan.mode == Mode::Together && plan.partner_area.is_some() {
            return Err(DatePlanRepoError::WrongMode);
        }
        let mut tx = self.pool.begin().await.map_err(database)?;
        // Lock order: couples → date_plans (DECISIONS P41, #27). The couple
        // row stays share-locked until commit, so an unlink cannot end it
        // before this plan is visible to its cancel step. A surprise plan
        // created while a link is still being committed by another
        // transaction does not see that couple and gets `couple_id` NULL, so
        // a later unlink will not cancel it. Accepted: it stays private to
        // its creator either way (privacy-neutral).
        let couple_id = sqlx::query_scalar!(
            r#"SELECT c.id FROM couple_members m
               JOIN couples c ON c.id = m.couple_id
               WHERE m.user_id = $1 AND m.left_at IS NULL AND c.unlinked_at IS NULL
               FOR SHARE OF c"#,
            plan.creator_id,
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(database)?;
        if plan.mode == Mode::Together && couple_id.is_none() {
            return Err(DatePlanRepoError::NotLinked);
        }
        let row = sqlx::query_as!(
            PlanRow,
            r#"INSERT INTO date_plans
                 (creator_id, couple_id, mode, starts_at, outing_budget_vnd, partner_area,
                  created_at, updated_at)
               VALUES ($1, $2, $3, $4, $5, $6, $7, $7)
               RETURNING id, creator_id, couple_id, mode, starts_at, outing_budget_vnd,
                         partner_area, status, cancel_reason, confirmed_item_id"#,
            plan.creator_id,
            couple_id,
            plan.mode.as_str(),
            plan.starts_at.trunc_subsecs(6),
            plan.outing_budget.vnd(),
            plan.partner_area.map(|area| area.name()),
            now,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(database)?;
        if let Some(budget) = plan.gift_budget {
            sqlx::query!(
                r#"INSERT INTO date_plan_gift_budgets (plan_id, user_id, amount_vnd)
                   VALUES ($1, $2, $3)"#,
                row.id,
                plan.creator_id,
                budget.vnd(),
            )
            .execute(&mut *tx)
            .await
            .map_err(database)?;
        }
        let created = DatePlan::try_from(row)?;
        tx.commit().await.map_err(database)?;
        Ok(created)
    }

    async fn get_for_viewer(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<(DatePlan, Viewer)>, DatePlanRepoError> {
        let row = sqlx::query_as!(
            PlanRow,
            r#"SELECT p.id, p.creator_id, p.couple_id, p.mode, p.starts_at,
                      p.outing_budget_vnd, p.partner_area, p.status, p.cancel_reason,
                      p.confirmed_item_id
               FROM date_plans p
               WHERE p.id = $1 AND (
                 (p.mode = 'surprise' AND p.creator_id = $2)
                 OR (p.mode = 'together' AND EXISTS (
                     SELECT 1 FROM couple_members m
                     WHERE m.couple_id = p.couple_id AND m.user_id = $2)))"#,
            plan_id,
            user_id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let plan = DatePlan::try_from(row)?;
        // The SQL checked membership; the domain rule decides the rest.
        Ok(visibility(&plan, user_id, true).map(|viewer| (plan, viewer)))
    }

    async fn list_for_user(
        &self,
        user_id: Uuid,
        scope: ListScope,
        now: DateTime<Utc>,
        page: Page,
    ) -> Result<(Vec<PlanListEntry>, i64), DatePlanRepoError> {
        let upcoming = scope == ListScope::Upcoming;
        // Same visibility rule as `get_for_viewer`, written with `IN` so
        // both plan indexes can be used.
        let total = sqlx::query_scalar!(
            r#"SELECT count(*) AS "count!" FROM date_plans p
               WHERE ((p.mode = 'surprise' AND p.creator_id = $1)
                      OR (p.mode = 'together' AND p.couple_id IN (
                          SELECT m.couple_id FROM couple_members m WHERE m.user_id = $1)))
                 AND ((p.status = 'active' AND p.starts_at > $2) = $3)"#,
            user_id,
            now,
            upcoming,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(database)?;
        // The confirmed line comes in the same query; `places` is not joined
        // (module boundary): the caller resolves catalogue names in one batch.
        let rows = sqlx::query!(
            r#"SELECT p.id, p.creator_id, p.couple_id, p.mode, p.starts_at,
                      p.outing_budget_vnd, p.partner_area, p.status, p.cancel_reason,
                      p.confirmed_item_id,
                      i.place_id AS "confirmed_place_id?",
                      i.custom_name AS "confirmed_custom_name?"
               FROM date_plans p
               LEFT JOIN date_plan_items i ON i.plan_id = p.id AND i.id = p.confirmed_item_id
               WHERE ((p.mode = 'surprise' AND p.creator_id = $1)
                      OR (p.mode = 'together' AND p.couple_id IN (
                          SELECT m.couple_id FROM couple_members m WHERE m.user_id = $1)))
                 AND ((p.status = 'active' AND p.starts_at > $2) = $3)
               ORDER BY CASE WHEN $3 THEN p.starts_at END ASC,
                        CASE WHEN NOT $3 THEN p.starts_at END DESC,
                        p.id
               LIMIT $4 OFFSET $5"#,
            user_id,
            now,
            upcoming,
            page.limit(),
            page.offset(),
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;
        let entries = rows
            .into_iter()
            .map(|row| {
                let confirmed = match (row.confirmed_place_id, row.confirmed_custom_name) {
                    (Some(place_id), None) => Some(ConfirmedPlace::Catalogue(place_id)),
                    (None, Some(name)) => Some(ConfirmedPlace::Custom(name)),
                    (None, None) if row.confirmed_item_id.is_none() => None,
                    _ => return Err(corrupt_msg("confirmed chat item is not a place card")),
                };
                let plan = DatePlan::try_from(PlanRow {
                    id: row.id,
                    creator_id: row.creator_id,
                    couple_id: row.couple_id,
                    mode: row.mode,
                    starts_at: row.starts_at,
                    outing_budget_vnd: row.outing_budget_vnd,
                    partner_area: row.partner_area,
                    status: row.status,
                    cancel_reason: row.cancel_reason,
                    confirmed_item_id: row.confirmed_item_id,
                })?;
                Ok(PlanListEntry { plan, confirmed })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok((entries, total))
    }

    async fn update(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        changes: &PlanChanges,
        now: DateTime<Utc>,
    ) -> Result<UpdateOutcome, DatePlanRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        let locked = lock_visible(&mut tx, plan_id, user_id).await?;
        require_open(&locked, now)?;
        let plan = locked.plan;
        if changes.partner_area.is_some() && plan.mode != Mode::Surprise {
            return Err(DatePlanRepoError::WrongMode);
        }
        // Stored timestamps keep microseconds; compare at that precision.
        let starts_at = changes
            .starts_at
            .map_or(plan.starts_at, |at| at.trunc_subsecs(6));
        let budget = changes
            .outing_budget
            .map_or(plan.outing_budget_vnd, Budget::vnd);
        let partner_area = match changes.partner_area {
            Some(area) => area.map(|area| area.name().to_owned()),
            None => plan.partner_area.clone(),
        };
        let time_changed = starts_at != plan.starts_at;
        let budget_changed = budget != plan.outing_budget_vnd;
        if !time_changed && !budget_changed && partner_area == plan.partner_area {
            return Ok(UpdateOutcome {
                plan,
                changed: false,
            });
        }
        let row = sqlx::query_as!(
            PlanRow,
            r#"UPDATE date_plans
               SET starts_at = $2, outing_budget_vnd = $3, partner_area = $4, updated_at = $5
               WHERE id = $1
               RETURNING id, creator_id, couple_id, mode, starts_at, outing_budget_vnd,
                         partner_area, status, cancel_reason, confirmed_item_id"#,
            plan_id,
            starts_at,
            budget,
            partner_area,
            now,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(database)?;
        if plan.mode == Mode::Together {
            if time_changed {
                insert_system_item(&mut tx, plan_id, user_id, SystemEvent::TimeChanged, now)
                    .await?;
            }
            if budget_changed {
                insert_system_item(&mut tx, plan_id, user_id, SystemEvent::BudgetChanged, now)
                    .await?;
            }
        }
        let updated = DatePlan::try_from(row)?;
        tx.commit().await.map_err(database)?;
        Ok(UpdateOutcome {
            plan: updated,
            changed: true,
        })
    }

    async fn cancel(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<CancelOutcome, DatePlanRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        let locked = lock_visible(&mut tx, plan_id, user_id).await?;
        if locked.plan.status == PlanStatus::Cancelled {
            return Ok(CancelOutcome::AlreadyCancelled);
        }
        require_open(&locked, now)?;
        sqlx::query!(
            r#"UPDATE date_plans
               SET status = 'cancelled', cancel_reason = $2, cancelled_at = $3, updated_at = $3
               WHERE id = $1"#,
            plan_id,
            CancelReason::ByUser.as_str(),
            now,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        sqlx::query!(
            r#"UPDATE date_plan_picks SET status = 'cancelled', resolved_at = $2
               WHERE plan_id = $1 AND status = 'pending'"#,
            plan_id,
            now,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        sqlx::query!(
            "DELETE FROM date_plan_locations WHERE plan_id = $1",
            plan_id
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        tx.commit().await.map_err(database)?;
        Ok(CancelOutcome::Cancelled)
    }

    async fn set_gift_budget(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        budget: Option<Budget>,
        now: DateTime<Utc>,
    ) -> Result<(), DatePlanRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        let locked = lock_visible(&mut tx, plan_id, user_id).await?;
        require_open(&locked, now)?;
        match budget {
            Some(budget) => sqlx::query!(
                r#"INSERT INTO date_plan_gift_budgets (plan_id, user_id, amount_vnd)
                   VALUES ($1, $2, $3)
                   ON CONFLICT (plan_id, user_id) DO UPDATE SET amount_vnd = EXCLUDED.amount_vnd"#,
                plan_id,
                user_id,
                budget.vnd(),
            )
            .execute(&mut *tx)
            .await
            .map_err(database)?,
            None => sqlx::query!(
                "DELETE FROM date_plan_gift_budgets WHERE plan_id = $1 AND user_id = $2",
                plan_id,
                user_id,
            )
            .execute(&mut *tx)
            .await
            .map_err(database)?,
        };
        tx.commit().await.map_err(database)?;
        Ok(())
    }

    async fn my_gift_budget(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<Budget>, DatePlanRepoError> {
        sqlx::query_scalar!(
            r#"SELECT amount_vnd FROM date_plan_gift_budgets
               WHERE plan_id = $1 AND user_id = $2"#,
            plan_id,
            user_id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database)?
        .map(|vnd| Budget::gift(vnd).map_err(corrupt))
        .transpose()
    }

    async fn upsert_location(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        location: &PlanLocation,
        now: DateTime<Utc>,
    ) -> Result<(), DatePlanRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        let locked = lock_visible(&mut tx, plan_id, user_id).await?;
        require_open(&locked, now)?;
        let point = stored_point(location);
        sqlx::query!(
            r#"INSERT INTO date_plan_locations (plan_id, user_id, lat, lng, source, updated_at)
               VALUES ($1, $2, $3, $4, $5, $6)
               ON CONFLICT (plan_id, user_id) DO UPDATE
               SET lat = EXCLUDED.lat, lng = EXCLUDED.lng, source = EXCLUDED.source,
                   updated_at = EXCLUDED.updated_at"#,
            plan_id,
            user_id,
            point.lat,
            point.lng,
            location.source().as_str(),
            now,
        )
        .execute(&mut *tx)
        .await
        .map_err(database)?;
        tx.commit().await.map_err(database)?;
        Ok(())
    }

    async fn location_flags(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
    ) -> Result<LocationFlags, DatePlanRepoError> {
        let row = sqlx::query!(
            r#"SELECT COALESCE(bool_or(user_id = $2), false) AS "mine!",
                      COALESCE(bool_or(user_id <> $2), false) AS "partner!"
               FROM date_plan_locations WHERE plan_id = $1"#,
            plan_id,
            user_id,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(database)?;
        Ok(LocationFlags {
            mine: row.mine,
            partner: row.partner,
        })
    }

    async fn locations(&self, plan_id: Uuid) -> Result<Vec<UserLocation>, DatePlanRepoError> {
        let rows = sqlx::query!(
            r#"SELECT user_id, lat, lng, source FROM date_plan_locations
               WHERE plan_id = $1 ORDER BY user_id"#,
            plan_id,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;
        rows.into_iter()
            .map(|row| {
                let point = GeoPoint::new(row.lat, row.lng).map_err(corrupt)?;
                let source = row.source.parse().map_err(corrupt)?;
                Ok(UserLocation {
                    user_id: row.user_id,
                    location: PlanLocation::from_stored(point, source),
                })
            })
            .collect()
    }

    async fn items(&self, plan_id: Uuid) -> Result<Vec<ChatItem>, DatePlanRepoError> {
        let rows = sqlx::query_as!(
            ItemRow,
            r#"SELECT id, plan_id, seq, kind, author_id, place_id, custom_name,
                      custom_address, quick_code, system_code, created_at
               FROM date_plan_items WHERE plan_id = $1 ORDER BY seq"#,
            plan_id,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;
        rows.into_iter().map(ChatItem::try_from).collect()
    }

    async fn pending_pick(&self, plan_id: Uuid) -> Result<Option<Pick>, DatePlanRepoError> {
        sqlx::query_as!(
            PickRow,
            r#"SELECT id, plan_id, item_id, proposer_id, status, created_at, resolved_at
               FROM date_plan_picks WHERE plan_id = $1 AND status = 'pending'"#,
            plan_id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database)?
        .map(Pick::try_from)
        .transpose()
    }

    async fn add_item(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        content: &ItemContent,
        now: DateTime<Utc>,
    ) -> Result<ChatItem, DatePlanRepoError> {
        if content.kind() == ItemKind::System {
            return Err(DatePlanRepoError::InvalidContent);
        }
        let mut tx = self.pool.begin().await.map_err(database)?;
        let locked = lock_visible(&mut tx, plan_id, user_id).await?;
        require_open(&locked, now)?;
        if locked.plan.mode != Mode::Together {
            return Err(DatePlanRepoError::WrongMode);
        }
        ensure_content_available(&mut tx, content).await?;
        let item = insert_item(&mut tx, plan_id, user_id, content, now, true).await?;
        tx.commit().await.map_err(database)?;
        Ok(item)
    }

    async fn propose_pick(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        item_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Pick, DatePlanRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        let locked = lock_visible(&mut tx, plan_id, user_id).await?;
        require_open(&locked, now)?;
        if locked.plan.mode != Mode::Together {
            return Err(DatePlanRepoError::WrongMode);
        }
        // Exact under the plan's row lock: a concurrent proposal waits above
        // and then sees this one.
        let pending = sqlx::query_scalar!(
            r#"SELECT EXISTS (
                   SELECT 1 FROM date_plan_picks WHERE plan_id = $1 AND status = 'pending'
               ) AS "pending!""#,
            plan_id,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(database)?;
        if pending {
            return Err(DatePlanRepoError::PickPending);
        }
        let item = sqlx::query!(
            "SELECT kind, place_id FROM date_plan_items WHERE plan_id = $1 AND id = $2",
            plan_id,
            item_id,
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(database)?
        .ok_or(DatePlanRepoError::ItemNotPickable)?;
        if item.kind != ItemKind::Place.as_str() {
            return Err(DatePlanRepoError::ItemNotPickable);
        }
        if let Some(place_id) = item.place_id {
            ensure_place_available(&mut tx, place_id).await?;
        }
        let row = sqlx::query_as!(
            PickRow,
            r#"INSERT INTO date_plan_picks (plan_id, item_id, proposer_id, status, created_at)
               VALUES ($1, $2, $3, 'pending', $4)
               RETURNING id, plan_id, item_id, proposer_id, status, created_at, resolved_at"#,
            plan_id,
            item_id,
            user_id,
            now,
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| {
            if violated_constraint(&error) == Some(UQ_PICKS_PENDING) {
                DatePlanRepoError::PickPending
            } else {
                database(error)
            }
        })?;
        let pick = Pick::try_from(row)?;
        tx.commit().await.map_err(database)?;
        Ok(pick)
    }

    async fn respond_pick(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        pick_id: Uuid,
        accept: bool,
        now: DateTime<Utc>,
    ) -> Result<Pick, DatePlanRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        let locked = lock_visible(&mut tx, plan_id, user_id).await?;
        require_open(&locked, now)?;
        if locked.plan.mode != Mode::Together {
            return Err(DatePlanRepoError::WrongMode);
        }
        let pick = lock_pending_pick(&mut tx, plan_id, pick_id)
            .await?
            .ok_or(DatePlanRepoError::PickNotPending)?;
        // Only the partner answers (P36).
        if pick.proposer_id == user_id {
            return Err(DatePlanRepoError::NotYourTurn);
        }
        if accept {
            let place_id = sqlx::query_scalar!(
                "SELECT place_id FROM date_plan_items WHERE plan_id = $1 AND id = $2",
                plan_id,
                pick.item_id,
            )
            .fetch_one(&mut *tx)
            .await
            .map_err(database)?;
            if let Some(place_id) = place_id {
                ensure_place_available(&mut tx, place_id).await?;
            }
            let resolved = resolve_pick(&mut tx, pick.id, PickStatus::Accepted, now).await?;
            set_confirmed_item(&mut tx, plan_id, pick.item_id, now).await?;
            insert_system_item(&mut tx, plan_id, user_id, SystemEvent::Confirmed, now).await?;
            tx.commit().await.map_err(database)?;
            Ok(resolved)
        } else {
            // An earlier confirmation stays until a new round is accepted.
            let resolved = resolve_pick(&mut tx, pick.id, PickStatus::Declined, now).await?;
            insert_system_item(&mut tx, plan_id, user_id, SystemEvent::PickDeclined, now).await?;
            tx.commit().await.map_err(database)?;
            Ok(resolved)
        }
    }

    async fn withdraw_pick(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        pick_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Option<Pick>, DatePlanRepoError> {
        let mut tx = self.pool.begin().await.map_err(database)?;
        let locked = lock_visible(&mut tx, plan_id, user_id).await?;
        require_open(&locked, now)?;
        if locked.plan.mode != Mode::Together {
            return Err(DatePlanRepoError::WrongMode);
        }
        let Some(pick) = lock_pending_pick(&mut tx, plan_id, pick_id).await? else {
            return Ok(None);
        };
        if pick.proposer_id != user_id {
            return Err(DatePlanRepoError::NotYourTurn);
        }
        let resolved = resolve_pick(&mut tx, pick.id, PickStatus::Withdrawn, now).await?;
        insert_system_item(&mut tx, plan_id, user_id, SystemEvent::PickWithdrawn, now).await?;
        tx.commit().await.map_err(database)?;
        Ok(Some(resolved))
    }

    async fn confirm_surprise(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
        place: &ItemContent,
        now: DateTime<Utc>,
    ) -> Result<DatePlan, DatePlanRepoError> {
        if !place.is_place() {
            return Err(DatePlanRepoError::InvalidContent);
        }
        let mut tx = self.pool.begin().await.map_err(database)?;
        let locked = lock_visible(&mut tx, plan_id, user_id).await?;
        require_open(&locked, now)?;
        if locked.plan.mode != Mode::Surprise {
            return Err(DatePlanRepoError::WrongMode);
        }
        ensure_content_available(&mut tx, place).await?;
        let item = insert_item(&mut tx, plan_id, user_id, place, now, true).await?;
        let confirmed = set_confirmed_item(&mut tx, plan_id, item.id, now).await?;
        tx.commit().await.map_err(database)?;
        Ok(confirmed)
    }

    async fn delete_stale_locations(&self, now: DateTime<Utc>) -> Result<u64, DatePlanRepoError> {
        // Takes no plan lock: only `date_plan_locations` rows are touched,
        // so the lock order holds. A cancel or an unlink deletes the
        // location rows of its plans too, and if a plan's start falls
        // between its `now` and this sweep's, both want the same rows. The
        // sweep never waits for them: it locks its rows first, in
        // `(plan_id, user_id)` order, and skips rows another transaction
        // holds (that transaction deletes them, or the next sweep does).
        // So it cannot deadlock with a user's request.
        let deleted = sqlx::query!(
            r#"DELETE FROM date_plan_locations
               WHERE (plan_id, user_id) IN (
                   SELECT l.plan_id, l.user_id
                   FROM date_plan_locations l
                   JOIN date_plans p ON p.id = l.plan_id
                   WHERE p.status = 'cancelled' OR p.starts_at <= $1
                   ORDER BY l.plan_id, l.user_id
                   FOR UPDATE OF l SKIP LOCKED
               )"#,
            now,
        )
        .execute(&self.pool)
        .await
        .map_err(database)?;
        Ok(deleted.rows_affected())
    }

    async fn gift_plans_for_user(
        &self,
        user_id: Uuid,
        now: DateTime<Utc>,
    ) -> Result<Vec<GiftPlan>, DatePlanRepoError> {
        // Same visibility rule as `list_for_user`; the budget join is keyed
        // on the reader too, so the partner's budget is never read (P32).
        let rows = sqlx::query_as!(
            GiftPlanRow,
            r#"SELECT p.id, p.creator_id, p.mode, p.couple_id, p.starts_at, p.created_at, p.status,
                      b.amount_vnd AS "my_gift_budget_vnd?"
               FROM date_plans p
               LEFT JOIN date_plan_gift_budgets b ON b.plan_id = p.id AND b.user_id = $1
               WHERE ((p.mode = 'surprise' AND p.creator_id = $1)
                      OR (p.mode = 'together' AND p.couple_id IN (
                          SELECT m.couple_id FROM couple_members m WHERE m.user_id = $1)))
                 AND p.status = 'active' AND p.starts_at > $2
               ORDER BY p.starts_at, p.id"#,
            user_id,
            now,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(database)?;
        rows.into_iter().map(GiftPlan::try_from).collect()
    }

    async fn gift_plan_for_user(
        &self,
        plan_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<GiftPlan>, DatePlanRepoError> {
        // Same visibility rule as `get_for_viewer`, and, as there, the
        // domain rule is applied again to the row.
        let row = sqlx::query_as!(
            GiftPlanRow,
            r#"SELECT p.id, p.creator_id, p.mode, p.couple_id, p.starts_at, p.created_at, p.status,
                      b.amount_vnd AS "my_gift_budget_vnd?"
               FROM date_plans p
               LEFT JOIN date_plan_gift_budgets b ON b.plan_id = p.id AND b.user_id = $2
               WHERE p.id = $1 AND (
                 (p.mode = 'surprise' AND p.creator_id = $2)
                 OR (p.mode = 'together' AND EXISTS (
                     SELECT 1 FROM couple_members m
                     WHERE m.couple_id = p.couple_id AND m.user_id = $2)))"#,
            plan_id,
            user_id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(database)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let creator_id = row.creator_id;
        let plan = GiftPlan::try_from(row)?;
        // The SQL checked membership; the domain rule decides the rest.
        Ok(viewer_of(plan.mode, creator_id, plan.couple_id, user_id, true).map(|_| plan))
    }
}

/// Database shape of a plan as gift suggestions read it.
struct GiftPlanRow {
    id: Uuid,
    creator_id: Uuid,
    mode: String,
    couple_id: Option<Uuid>,
    starts_at: DateTime<Utc>,
    created_at: DateTime<Utc>,
    status: String,
    my_gift_budget_vnd: Option<i64>,
}

impl TryFrom<GiftPlanRow> for GiftPlan {
    type Error = DatePlanRepoError;

    fn try_from(row: GiftPlanRow) -> Result<Self, Self::Error> {
        Ok(Self {
            plan_id: row.id,
            mode: row.mode.parse::<Mode>().map_err(corrupt)?,
            couple_id: row.couple_id,
            starts_at: row.starts_at,
            created_at: row.created_at,
            status: row.status.parse::<PlanStatus>().map_err(corrupt)?,
            my_gift_budget_vnd: row.my_gift_budget_vnd,
        })
    }
}

/// The unique index or constraint a database error violated, if any.
fn violated_constraint(error: &sqlx::Error) -> Option<&str> {
    error.as_database_error().and_then(|db| db.constraint())
}

fn database(error: sqlx::Error) -> DatePlanRepoError {
    DatePlanRepoError::Database(Box::new(error))
}

/// A stored value that the domain rejects. Only possible if the tables were
/// changed outside the API; reported as a storage error.
fn corrupt(error: impl std::error::Error + Send + Sync + 'static) -> DatePlanRepoError {
    DatePlanRepoError::Database(Box::new(error))
}

fn corrupt_msg(message: &'static str) -> DatePlanRepoError {
    DatePlanRepoError::Database(message.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gps_points_are_rounded_again_before_storage() {
        let raw = GeoPoint::new(10.77649, 106.70351).expect("inside");
        let gps = PlanLocation::from_stored(raw, LocationSource::Gps);
        let stored = stored_point(&gps);
        assert_eq!((stored.lat, stored.lng), (10.78, 106.70));
        // Area centres are public and stored as they are.
        let area = PlanLocation::from_stored(raw, LocationSource::Area);
        let stored = stored_point(&area);
        assert_eq!((stored.lat, stored.lng), (10.77649, 106.70351));
    }
}
