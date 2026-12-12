//! The first checks every chat and pick use case shares (plan 3 Task 7).

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::modules::date_plans::application::DatePlansError;
use crate::modules::date_plans::domain::{DatePlan, DatePlanRepository, Mode, Phase, Viewer};

/// The plan for a chat write and how the user sees it, checked in this
/// order: `NotFound` when the user may not see it (P31: the partner's
/// surprise plan too, never 403 or 409), `PlanClosed` once it has started or was cancelled, `WrongMode`
/// unless it is a `mode` plan. The repository checks the same under the
/// plan's row lock (and that a together plan's couple is still linked).
pub(crate) async fn open_plan<R: DatePlanRepository>(
    plans: &R,
    plan_id: Uuid,
    user_id: Uuid,
    mode: Mode,
    now: DateTime<Utc>,
) -> Result<(DatePlan, Viewer), DatePlansError> {
    let (plan, viewer) = plans
        .get_for_viewer(plan_id, user_id)
        .await?
        .ok_or(DatePlansError::NotFound)?;
    if plan.phase(now) != Phase::Upcoming {
        return Err(DatePlansError::PlanClosed);
    }
    if plan.mode != mode {
        return Err(DatePlansError::WrongMode);
    }
    Ok((plan, viewer))
}
