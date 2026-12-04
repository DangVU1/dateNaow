//! Date plans application layer: the use cases of plans, private gift
//! budgets and locations (plan 3 Task 5), place suggestions (Task 6), the
//! module's error type, the `PlanEvents` port and the `PlanDetail` every
//! answer is built from.
//!
//! Every use case reads the user id from the actor, never from the client,
//! and asks the repository for the plan **as that user** first: a plan the
//! user may not see answers 404 exactly like a plan that does not exist
//! (P31). Input that does not depend on the plan is checked before that, so
//! a 422 never says anything about a plan.

pub mod cancel_plan;
pub mod create_plan;
pub mod error;
pub mod get_plan;
pub mod get_suggestions;
pub mod list_plans;
pub mod plan_detail;
pub mod ports;
pub mod set_gift_budget;
pub mod set_location;
#[cfg(test)]
mod suggestions_tests;
#[cfg(test)]
pub(crate) mod test_support;
pub mod update_plan;
#[cfg(test)]
mod use_cases_tests;
pub mod validation;

pub use error::DatePlansError;
pub use plan_detail::{Author, ItemBody, ItemView, PendingPickView, PlanDetail, PlanDetails};
pub use ports::{NoopPlanEvents, PlanEvents};

use crate::modules::date_plans::domain::Areas;

/// The names of the "Chọn quận" list (plan 3 Appendix A), in list order.
/// Names only: the centres never leave the server.
pub fn area_names() -> Vec<&'static str> {
    Areas::names().collect()
}
