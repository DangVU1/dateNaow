//! Ports of the couples application layer.

use uuid::Uuid;

/// Tells the date plans module that an unlink cancelled some plans (P41),
/// so the people watching those plans can leave them. Called by
/// `UnlinkHandler` **after** the unlink transaction has committed, and only
/// when at least one plan was cancelled.
///
/// Plan 3 Task 9 implements it with the WebSocket hub (which forwards to
/// `PlanEvents::cancelled`); until then the app uses [`NoopDatePlanEvents`].
pub trait DatePlanEvents: Send + Sync {
    fn plans_cancelled(&self, plan_ids: &[Uuid]);
}

/// Sends nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopDatePlanEvents;

impl DatePlanEvents for NoopDatePlanEvents {
    fn plans_cancelled(&self, _plan_ids: &[Uuid]) {}
}
