//! `DatePlanHub`: the in-process fan-out of plan signals to the open date
//! plan WebSockets (P42).
//!
//! One `broadcast` channel per watched plan, created by the first
//! subscriber and removed as soon as nobody listens: when the last
//! `PlanSubscription` is dropped, or when a send finds no receiver. Sending
//! to a plan nobody watches does nothing.
//!
//! The map sits behind a `std::sync::Mutex`: it is held for a map lookup
//! only, never across an `.await` (CLAUDE.md §16). A poisoned lock is
//! recovered rather than turned into a panic: the map holds only senders,
//! which stay valid whatever a panicking thread was doing.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;
use uuid::Uuid;

use crate::modules::couples::application::DatePlanEvents;
use crate::modules::date_plans::application::PlanEvents;

/// Signals queued per plan before a slow listener lags (P42). A lagging
/// listener gets `Changed` and reloads, so nothing is lost.
pub const CHANNEL_CAPACITY: usize = 16;

/// What a watcher of a plan is told. No data: the client reloads the plan
/// over REST, where every permission is checked (P42).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanEvent {
    /// Something both people see changed: reload the plan.
    Changed,
    /// The plan was cancelled: leave it.
    Cancelled,
}

type Channels = HashMap<Uuid, broadcast::Sender<PlanEvent>>;

/// The plan channels of the process. Shared as `Arc<DatePlanHub>` and used
/// both as the `PlanEvents` of the date plan use cases and as the
/// `DatePlanEvents` of the unlink use case.
#[derive(Debug, Default)]
pub struct DatePlanHub {
    channels: Mutex<Channels>,
}

impl DatePlanHub {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts listening to `plan_id`. Signals sent from now on are
    /// delivered to the subscription, in order. Dropping the subscription
    /// stops listening and removes the plan's channel if it was the last
    /// listener.
    pub fn subscribe(self: &Arc<Self>, plan_id: Uuid) -> PlanSubscription {
        let receiver = self
            .lock()
            .entry(plan_id)
            .or_insert_with(|| broadcast::channel(CHANNEL_CAPACITY).0)
            .subscribe();
        PlanSubscription {
            hub: Arc::clone(self),
            plan_id,
            receiver: Some(receiver),
        }
    }

    /// Sends `event` to the listeners of `plan_id`, if any. A channel found
    /// without listeners is removed.
    fn send(&self, plan_id: Uuid, event: PlanEvent) {
        let mut channels = self.lock();
        if let Some(sender) = channels.get(&plan_id)
            && sender.send(event).is_err()
        {
            // `send` fails only when there is no receiver left.
            channels.remove(&plan_id);
        }
    }

    /// Number of plans someone is watching (plans with a channel). For
    /// tests and diagnostics: says nothing about who watches.
    pub fn watched_plan_count(&self) -> usize {
        self.lock().len()
    }

    fn lock(&self) -> MutexGuard<'_, Channels> {
        self.channels
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl PlanEvents for DatePlanHub {
    fn changed(&self, plan_id: Uuid) {
        self.send(plan_id, PlanEvent::Changed);
    }

    fn cancelled(&self, plan_ids: &[Uuid]) {
        for &plan_id in plan_ids {
            self.send(plan_id, PlanEvent::Cancelled);
        }
    }
}

/// Unlinking cancels plans (P41): their watchers are told `Cancelled`,
/// exactly like a cancel by a user.
impl DatePlanEvents for DatePlanHub {
    fn plans_cancelled(&self, plan_ids: &[Uuid]) {
        PlanEvents::cancelled(self, plan_ids);
    }
}

/// One listener of one plan. Removes the plan's channel from the hub when
/// dropped as its last listener.
#[derive(Debug)]
pub struct PlanSubscription {
    hub: Arc<DatePlanHub>,
    plan_id: Uuid,
    /// Always `Some` until `drop`, which takes it out to drop it first.
    receiver: Option<broadcast::Receiver<PlanEvent>>,
}

impl PlanSubscription {
    /// The next signal. A listener that fell more than `CHANNEL_CAPACITY`
    /// signals behind gets `Changed` (reload everything) and then the
    /// signals still queued. `None` once the channel is gone, which cannot
    /// happen while this subscription lives (the hub keeps the sender while
    /// a receiver exists); the caller just stops listening.
    pub async fn next(&mut self) -> Option<PlanEvent> {
        let receiver = self.receiver.as_mut()?;
        match receiver.recv().await {
            Ok(event) => Some(event),
            Err(RecvError::Lagged(_)) => Some(PlanEvent::Changed),
            Err(RecvError::Closed) => None,
        }
    }
}

impl Drop for PlanSubscription {
    fn drop(&mut self) {
        // Drop the receiver and look at the count under the lock: new
        // receivers are only made under it (`subscribe`), so a subscriber
        // racing with this drop either joins before (the channel stays) or
        // after the removal (it makes a new channel).
        let mut channels = self.hub.lock();
        drop(self.receiver.take());
        if channels
            .get(&self.plan_id)
            .is_some_and(|sender| sender.receiver_count() == 0)
        {
            channels.remove(&self.plan_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const WAIT: Duration = Duration::from_secs(1);

    fn plan() -> Uuid {
        Uuid::new_v4()
    }

    async fn next(subscription: &mut PlanSubscription) -> Option<PlanEvent> {
        tokio::time::timeout(WAIT, subscription.next())
            .await
            .expect("a signal within a second")
    }

    /// Nothing is waiting: `true` when no signal is ready right now.
    async fn nothing_queued(subscription: &mut PlanSubscription) -> bool {
        tokio::time::timeout(Duration::from_millis(20), subscription.next())
            .await
            .is_err()
    }

    #[tokio::test]
    async fn send_without_receivers_is_ignored_and_channel_dropped() {
        let hub = Arc::new(DatePlanHub::new());
        let id = plan();

        // Nobody listens: nothing happens, no channel is made.
        hub.changed(id);
        hub.cancelled(&[id, plan()]);
        assert_eq!(hub.watched_plan_count(), 0);

        // The last listener leaves: its channel goes with it.
        let first = hub.subscribe(id);
        let second = hub.subscribe(id);
        assert_eq!(hub.watched_plan_count(), 1);
        drop(first);
        assert_eq!(hub.watched_plan_count(), 1, "one listener is left");
        drop(second);
        assert_eq!(hub.watched_plan_count(), 0);

        // A channel left without receivers (not possible through
        // `PlanSubscription`, but the send path cleans it up anyway).
        hub.lock()
            .insert(id, broadcast::channel(CHANNEL_CAPACITY).0);
        hub.changed(id);
        assert_eq!(hub.watched_plan_count(), 0);
    }

    #[tokio::test]
    async fn listeners_get_signals_of_their_plan_only() {
        let hub = Arc::new(DatePlanHub::new());
        let (mine, other) = (plan(), plan());
        let mut an = hub.subscribe(mine);
        let mut binh = hub.subscribe(mine);
        let mut stranger = hub.subscribe(other);

        hub.changed(mine);
        hub.cancelled(&[mine]);

        for subscription in [&mut an, &mut binh] {
            assert_eq!(next(subscription).await, Some(PlanEvent::Changed));
            assert_eq!(next(subscription).await, Some(PlanEvent::Cancelled));
            assert!(nothing_queued(subscription).await);
        }
        assert!(nothing_queued(&mut stranger).await);
    }

    #[tokio::test]
    async fn lagged_receiver_gets_changed() {
        let hub = Arc::new(DatePlanHub::new());
        let id = plan();
        let mut slow = hub.subscribe(id);

        // One more signal than the channel holds: the oldest is lost, and
        // the listener is told `Changed` (reload) instead of an error,
        // although only `Cancelled` was sent.
        for _ in 0..=CHANNEL_CAPACITY {
            hub.cancelled(&[id]);
        }
        assert_eq!(next(&mut slow).await, Some(PlanEvent::Changed));
        // Then the signals still queued, the newest last.
        for _ in 0..CHANNEL_CAPACITY {
            assert_eq!(next(&mut slow).await, Some(PlanEvent::Cancelled));
        }
        assert!(nothing_queued(&mut slow).await);
    }

    #[tokio::test]
    async fn unlink_forwards_to_cancelled() {
        let hub = Arc::new(DatePlanHub::new());
        let (first, second) = (plan(), plan());
        let mut a = hub.subscribe(first);
        let mut b = hub.subscribe(second);

        DatePlanEvents::plans_cancelled(hub.as_ref(), &[first, second]);

        assert_eq!(next(&mut a).await, Some(PlanEvent::Cancelled));
        assert_eq!(next(&mut b).await, Some(PlanEvent::Cancelled));
    }

    #[tokio::test]
    async fn a_poisoned_lock_is_recovered() {
        let hub = Arc::new(DatePlanHub::new());
        let poisoner = Arc::clone(&hub);
        let _ = std::thread::spawn(move || {
            let _guard = poisoner.channels.lock();
            panic!("poison the hub lock");
        })
        .join();
        assert!(hub.channels.is_poisoned());

        let id = plan();
        let mut listener = hub.subscribe(id);
        hub.changed(id);
        assert_eq!(next(&mut listener).await, Some(PlanEvent::Changed));
        drop(listener);
        assert_eq!(hub.watched_plan_count(), 0);
    }
}
