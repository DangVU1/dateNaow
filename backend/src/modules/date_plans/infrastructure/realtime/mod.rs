//! Realtime signals of date plans over WebSocket (P42): the in-process hub
//! that the use cases notify after their commits.

mod hub;

pub use hub::{CHANNEL_CAPACITY, DatePlanHub, PlanEvent, PlanSubscription};
