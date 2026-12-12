//! Ports of the date plans application layer.

use uuid::Uuid;

/// Tells the people watching a plan that it changed (P42). Called by the use
/// cases **after** their transaction has committed, so a listener that
/// reloads the plan always sees the change.
///
/// Signals carry no data. Writes that are private to one person (the gift
/// budget, the location, reading suggestions) send nothing: a reload on the
/// partner's screen would tell them "the other one just did something
/// private".
///
/// The app implements it with the WebSocket hub
/// (`date_plans::infrastructure::DatePlanHub`); unit tests record the calls.
pub trait PlanEvents: Send + Sync {
    /// Something visible to both changed (a line, a pick, the time or the
    /// outing budget): listeners reload the plan.
    fn changed(&self, plan_id: Uuid);

    /// The plans were cancelled: listeners leave them.
    fn cancelled(&self, plan_ids: &[Uuid]);
}

/// Sends nothing. For tests and tools that build use cases without a hub.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopPlanEvents;

impl PlanEvents for NoopPlanEvents {
    fn changed(&self, _plan_id: Uuid) {}

    fn cancelled(&self, _plan_ids: &[Uuid]) {}
}
