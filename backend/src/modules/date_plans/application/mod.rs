//! Date plans application layer: the use cases of plans, private gift
//! budgets and locations (plan 3 Task 5), place suggestions (Task 6), the
//! place-picking chat, picks and confirming a surprise plan's place
//! (Task 7), who may watch a plan over WebSocket (Task 9), the module's
//! error type, the `PlanEvents` port and the `PlanDetail` every answer is
//! built from. Plan 4 adds two internal reads for gift suggestions
//! (`list_gift_plans`, `get_gift_plan`): same visibility, own budget only.
//!
//! Every use case reads the user id from the actor, never from the client,
//! and asks the repository for the plan **as that user** first: a plan the
//! user may not see answers 404 exactly like a plan that does not exist
//! (P31). Input that does not depend on the plan is checked before that, so
//! a 422 never says anything about a plan. The chat writes of Task 7 are
//! the exception: they count a `date_plan_chat` attempt before checking
//! their body (a body refused with 422 counts too; a malformed body is
//! refused with 400 by the HTTP layer and is not counted), so they check
//! the body after
//! the plan; a 422 then only reaches someone who may see the plan anyway.

pub mod add_item;
pub mod cancel_plan;
mod chat;
#[cfg(test)]
mod chat_tests;
pub mod confirm_surprise;
pub mod create_plan;
pub mod error;
pub mod get_gift_plan;
pub mod get_plan;
pub mod get_suggestions;
#[cfg(test)]
mod gift_plans_tests;
pub mod list_gift_plans;
pub mod list_plans;
pub mod plan_detail;
pub mod ports;
pub mod propose_pick;
pub mod respond_pick;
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
pub mod watch_plan;
pub mod withdraw_pick;

pub use error::DatePlansError;
pub use plan_detail::{Author, ItemBody, ItemView, PendingPickView, PlanDetail, PlanDetails};
pub use ports::{NoopPlanEvents, PlanEvents};

use crate::modules::date_plans::domain::Areas;

/// The names of the "Chọn quận" list (plan 3 Appendix A), in list order.
/// Names only: the centres never leave the server.
pub fn area_names() -> Vec<&'static str> {
    Areas::names().collect()
}
