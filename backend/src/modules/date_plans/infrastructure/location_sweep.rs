//! The hourly sweep of stale locations (P48, DECISIONS #39): the backend's
//! only background task. It deletes the stored locations of plans that are
//! over or cancelled, so they do not stay in the database when nobody opens
//! the plan again (spec §7.1, P33).

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use tokio::time::MissedTickBehavior;

use crate::modules::date_plans::domain::DatePlanRepository;
use crate::shared::clock::Clock;

/// How often the sweep runs (P48).
pub const LOCATION_SWEEP_PERIOD: Duration = Duration::from_secs(60 * 60);

/// Runs `delete_stale_locations(now)` at once and then every `period`,
/// until `shutdown` resolves. A failed sweep is logged and the loop goes
/// on; the next tick tries again. A sweep already running when `shutdown`
/// resolves is finished first (one short `DELETE`). Logs only counts, never
/// coordinates (P43).
pub async fn run_location_sweep<R: DatePlanRepository>(
    repo: R,
    clock: Arc<dyn Clock>,
    period: Duration,
    shutdown: impl Future<Output = ()> + Send,
) {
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
        match repo.delete_stale_locations(clock.now()).await {
            Ok(0) => tracing::debug!("location sweep: nothing to delete"),
            Ok(deleted) => tracing::info!(deleted, "location sweep deleted stale locations"),
            Err(error) => {
                tracing::error!(?error, "location sweep failed; retrying at the next tick")
            }
        }
    }
    tracing::info!("location sweep stopped");
}
