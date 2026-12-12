//! Ports of the couples application layer.

use uuid::Uuid;

/// Tells the date plans module that an unlink cancelled some plans (P41),
/// so the people watching those plans can leave them. Called by
/// `UnlinkHandler` **after** the unlink transaction has committed, and only
/// when at least one plan was cancelled.
///
/// The app implements it with the WebSocket hub of `date_plans`
/// (`DatePlanHub`, which forwards to `PlanEvents::cancelled`), so this layer
/// does not depend on `date_plans`.
pub trait DatePlanEvents: Send + Sync {
    fn plans_cancelled(&self, plan_ids: &[Uuid]);
}

/// Sends nothing. For tests and tools that build use cases without a hub.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoopDatePlanEvents;

impl DatePlanEvents for NoopDatePlanEvents {
    fn plans_cancelled(&self, _plan_ids: &[Uuid]) {}
}
