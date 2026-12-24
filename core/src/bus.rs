//! The core's in-memory event bus (spec 003, C-24 to C-27).
//!
//! Every [`BusItem`] is validated, kept in a bounded history and fanned out
//! to every live subscriber. A new subscriber gets the history as a snapshot
//! and then the live stream, with no gap and no duplicate between the two.
//!
//! # Why `tokio::sync::broadcast`
//!
//! The live stream is a `tokio::sync::broadcast` channel. Its send never
//! waits for receivers, every receiver has its own read position in a shared
//! bounded ring, and a receiver that falls behind loses its oldest unread
//! values and is told how many with `RecvError::Lagged`. That is exactly
//! C-26, so the bus does not reimplement it with per-subscriber queues. It
//! also gives async, blocking and non-blocking receive for free. The cost is
//! that the queue capacity is per bus, not per subscriber: every subscriber
//! of one bus has the same queue size ([`BusConfig::queue`]).
//!
//! # Snapshot to live handover
//!
//! The history and the broadcast sender sit behind one mutex:
//!
//! - [`EventBus::publish`] takes the lock, appends the item to the history
//!   and sends it to the channel, then releases the lock.
//! - [`EventBus::subscribe`] takes the same lock, clones the history and
//!   creates a receiver with `Sender::subscribe`, then releases the lock.
//!
//! A broadcast receiver only sees values sent after it was created. Since a
//! publish is entirely before or entirely after a subscribe, each item is
//! either already in the snapshot (published before) or will reach the
//! receiver (published after), never both and never neither. The only way
//! to lose a live item afterwards is to lag, and that is always reported
//! with a [`BusFrame::Lagged`].
//!
//! The lock is held only to push one item and do a non-blocking send, or to
//! clone the history, so `publish` never waits for a subscriber to read.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};

use tokio::sync::broadcast;

use colmena_contracts::ContractError;
pub use colmena_contracts::{BusFrame, BusItem};

/// Default number of items kept in the history ([`BusConfig::history`]).
pub const DEFAULT_HISTORY: usize = 10_000;
/// Default capacity of each live queue ([`BusConfig::queue`]).
pub const DEFAULT_QUEUE: usize = 1_024;
/// Largest live queue capacity. Larger values are lowered to it.
pub const MAX_QUEUE: usize = 1 << 20;

/// Sizes of an [`EventBus`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusConfig {
    /// How many of the latest items the history keeps for new subscribers.
    /// `0` keeps none.
    pub history: usize,
    /// How many unread live items each subscriber can have before the
    /// oldest are dropped. Between 1 and [`MAX_QUEUE`]; other values are
    /// raised or lowered to fit. The broadcast channel rounds it up to a
    /// power of two, so a subscriber may hold a few more items than this.
    pub queue: usize,
}

impl Default for BusConfig {
    fn default() -> Self {
        Self {
            history: DEFAULT_HISTORY,
            queue: DEFAULT_QUEUE,
        }
    }
}

/// The in-memory event bus. Cheap to clone: every clone is the same bus.
#[derive(Debug, Clone)]
pub struct EventBus {
    shared: Arc<Mutex<State>>,
}

#[derive(Debug)]
struct State {
    history: VecDeque<BusItem>,
    history_cap: usize,
    sender: broadcast::Sender<BusItem>,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBus {
    /// A bus with the default sizes: 10,000 items of history and a live
    /// queue of 1,024 items per subscriber.
    pub fn new() -> Self {
        Self::with_config(BusConfig::default())
    }

    /// A bus with the given sizes.
    pub fn with_config(config: BusConfig) -> Self {
        let queue = config.queue.clamp(1, MAX_QUEUE);
        let (sender, _) = broadcast::channel(queue);
        Self {
            shared: Arc::new(Mutex::new(State {
                // Grows on demand, so a large history costs nothing until used.
                history: VecDeque::with_capacity(config.history.min(1024)),
                history_cap: config.history,
                sender,
            })),
        }
    }

    /// Validates `item` and, if it is valid, adds it to the history and
    /// sends it to every live subscriber. An invalid item is returned as an
    /// error and is never stored or delivered.
    ///
    /// Never waits for subscribers: a full queue drops its oldest item
    /// instead (C-26).
    pub fn publish(&self, item: BusItem) -> Result<(), ContractError> {
        // Validate before taking the lock, so a bad item costs other
        // publishers nothing.
        item.validate()?;
        let mut state = self.lock();
        if state.history_cap > 0 {
            if state.history.len() == state.history_cap {
                state.history.pop_front();
            }
            state.history.push_back(item.clone());
        }
        // `send` only fails when there is no receiver, which is fine: the
        // item is still in the history for the next subscriber.
        let _ = state.sender.send(item);
        Ok(())
    }

    /// The current history and a live receiver for everything published
    /// after it, taken under the publish lock (see the module docs).
    pub fn subscribe(&self) -> Subscription {
        let state = self.lock();
        let snapshot = state.history.iter().cloned().collect();
        let receiver = state.sender.subscribe();
        drop(state);
        Subscription {
            snapshot,
            live: LiveReceiver { receiver },
        }
    }

    /// How many items the history holds now.
    pub fn history_len(&self) -> usize {
        self.lock().history.len()
    }

    /// How many live receivers exist now.
    pub fn subscriber_count(&self) -> usize {
        self.lock().sender.receiver_count()
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // Nothing panics while the lock is held except an allocation
        // failure, and the state stays consistent even then, so a poisoned
        // lock is safe to keep using.
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// What [`EventBus::subscribe`] returns.
#[derive(Debug)]
pub struct Subscription {
    /// The history at the time of subscribing, oldest first. Its length is
    /// bounded by [`BusConfig::history`], not by the live queue.
    pub snapshot: Vec<BusItem>,
    /// Every item published after the snapshot, in publish order.
    pub live: LiveReceiver,
}

/// The live half of a [`Subscription`].
///
/// Each receive returns either the next item or, if this receiver's queue
/// overflowed since the last receive, one [`BusFrame::Lagged`] first. It
/// never returns [`BusFrame::SnapshotEnd`]: that frame is for whoever
/// forwards the snapshot, such as the desktop app.
#[derive(Debug)]
pub struct LiveReceiver {
    receiver: broadcast::Receiver<BusItem>,
}

impl LiveReceiver {
    /// Waits for the next frame. `None` once every handle to the bus is
    /// dropped and the queue is empty.
    pub async fn recv(&mut self) -> Option<BusFrame> {
        frame(self.receiver.recv().await)
    }

    /// Like [`recv`](Self::recv), but blocks the thread. Must not be called
    /// from inside an async runtime (it panics there, as tokio's does).
    pub fn blocking_recv(&mut self) -> Option<BusFrame> {
        frame(self.receiver.blocking_recv())
    }

    /// The next frame if one is ready, without waiting. `None` when nothing
    /// is queued or the bus is gone.
    pub fn try_recv(&mut self) -> Option<BusFrame> {
        use broadcast::error::TryRecvError;
        match self.receiver.try_recv() {
            Ok(item) => Some(BusFrame::Item(item)),
            Err(TryRecvError::Lagged(missed)) => Some(BusFrame::Lagged { missed }),
            Err(TryRecvError::Empty | TryRecvError::Closed) => None,
        }
    }
}

fn frame(result: Result<BusItem, broadcast::error::RecvError>) -> Option<BusFrame> {
    use broadcast::error::RecvError;
    match result {
        Ok(item) => Some(BusFrame::Item(item)),
        Err(RecvError::Lagged(missed)) => Some(BusFrame::Lagged { missed }),
        Err(RecvError::Closed) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use colmena_contracts::{
        Activity, AgentKind, AgentRef, Event, EventId, EventKind, EventSource, Timestamp,
        SCHEMA_VERSION,
    };
    use std::time::{Duration, Instant};

    fn event(i: usize) -> BusItem {
        BusItem::Event(Event {
            v: SCHEMA_VERSION,
            id: EventId::new(),
            time: Timestamp::now(),
            agent: AgentRef {
                id: "agent-1".into(),
                kind: AgentKind::ClaudeCode,
                name: "Agent".into(),
            },
            parent_agent: None,
            source: EventSource::Core,
            kind: EventKind::Note,
            tool: None,
            activity: Activity::Running,
            text: i.to_string(),
            task: None,
            branch: None,
            worktree: None,
            criteria: Vec::new(),
            message: None,
        })
    }

    fn index(item: &BusItem) -> usize {
        match item {
            BusItem::Event(e) => e.text.parse().unwrap(),
            BusItem::Message(_) => panic!("unexpected message"),
        }
    }

    fn item(frame: BusFrame) -> BusItem {
        match frame {
            BusFrame::Item(item) => item,
            other => panic!("expected an item, got {other:?}"),
        }
    }

    #[test]
    fn c24_bus_is_clone_send_sync() {
        fn check<T: Clone + Send + Sync + 'static>() {}
        check::<EventBus>();
    }

    /// C-24: an invalid item is returned as an error and reaches neither the
    /// history nor any subscriber.
    #[test]
    fn c24_rejects_invalid() {
        let bus = EventBus::new();
        let mut sub = bus.subscribe();

        let mut bad = event(0);
        if let BusItem::Event(e) = &mut bad {
            e.agent.id = String::new();
        }
        let err = bus.publish(bad).unwrap_err();
        assert_eq!(err.code(), "empty");

        let mut bad = event(1);
        if let BusItem::Event(e) = &mut bad {
            e.v = 2;
        }
        assert_eq!(bus.publish(bad).unwrap_err().code(), "version");

        assert_eq!(bus.history_len(), 0);
        assert_eq!(sub.live.try_recv(), None);
        assert!(bus.subscribe().snapshot.is_empty());

        // A valid item after them goes through.
        bus.publish(event(2)).unwrap();
        assert_eq!(index(&item(sub.live.try_recv().unwrap())), 2);
    }

    /// C-24: three subscribers each receive the same 100 items, in publish
    /// order.
    #[test]
    fn c24_fan_out() {
        let bus = EventBus::new();
        let subs: Vec<_> = (0..3).map(|_| bus.subscribe()).collect();
        assert_eq!(bus.subscriber_count(), 3);

        let published: Vec<_> = (0..100).map(event).collect();
        let publisher = {
            let bus = bus.clone();
            let items = published.clone();
            std::thread::spawn(move || {
                for item in items {
                    bus.publish(item).unwrap();
                }
            })
        };

        let readers: Vec<_> = subs
            .into_iter()
            .map(|mut sub| {
                std::thread::spawn(move || {
                    assert!(sub.snapshot.is_empty());
                    (0..100)
                        .map(|_| item(sub.live.blocking_recv().unwrap()))
                        .collect::<Vec<_>>()
                })
            })
            .collect();

        publisher.join().unwrap();
        for reader in readers {
            assert_eq!(reader.join().unwrap(), published);
        }
    }

    /// C-25: one thread publishes 5,000 items while another subscribes.
    /// Snapshot plus live is exactly the published sequence: no gap, no
    /// duplicate.
    #[test]
    fn c25_snapshot_then_live() {
        const N: usize = 5_000;
        // Many rounds, so the subscribe lands at many different points.
        for round in 0..20 {
            let bus = EventBus::with_config(BusConfig {
                history: 10_000,
                // Large enough that the live part never lags here.
                queue: 8_192,
            });
            let published: Vec<_> = (0..N).map(event).collect();

            let publisher = {
                let bus = bus.clone();
                let items = published.clone();
                std::thread::spawn(move || {
                    for item in items {
                        bus.publish(item).unwrap();
                    }
                })
            };
            let subscriber = {
                let bus = bus.clone();
                std::thread::spawn(move || {
                    // Let the publisher get going, by a different amount
                    // each round.
                    for _ in 0..round * 50 {
                        std::thread::yield_now();
                    }
                    let mut sub = bus.subscribe();
                    let mut seen = std::mem::take(&mut sub.snapshot);
                    let from_snapshot = seen.len();
                    while seen.len() < N {
                        seen.push(item(sub.live.blocking_recv().unwrap()));
                    }
                    (from_snapshot, seen)
                })
            };

            publisher.join().unwrap();
            let (from_snapshot, seen) = subscriber.join().unwrap();
            assert!(from_snapshot <= N);
            assert_eq!(seen, published, "round {round}, snapshot {from_snapshot}");
        }
    }

    /// C-25: the snapshot is bounded by the history size, not by the live
    /// queue, and keeps the latest items.
    #[test]
    fn c25_history_keeps_latest() {
        let bus = EventBus::with_config(BusConfig {
            history: 300,
            queue: 4,
        });
        for i in 0..1_000 {
            bus.publish(event(i)).unwrap();
        }
        let sub = bus.subscribe();
        let indexes: Vec<_> = sub.snapshot.iter().map(index).collect();
        assert_eq!(indexes, (700..1_000).collect::<Vec<_>>());
        assert_eq!(BusConfig::default().history, 10_000);
        assert_eq!(BusConfig::default().queue, 1_024);
    }

    /// C-26: a subscriber that does not read loses its oldest unread items,
    /// gets one `Lagged` with the right count and then the rest in order,
    /// while the publisher and a reading subscriber are not affected.
    #[test]
    fn c26_slow_subscriber_lags() {
        let bus = EventBus::with_config(BusConfig {
            history: 0,
            queue: 4,
        });
        let mut slow = bus.subscribe();
        let mut fast = bus.subscribe();

        let started = Instant::now();
        for i in 0..10 {
            bus.publish(event(i)).unwrap();
            assert_eq!(index(&item(fast.live.try_recv().unwrap())), i);
        }
        assert!(started.elapsed() < Duration::from_secs(1));
        assert_eq!(fast.live.try_recv(), None);

        assert_eq!(slow.live.try_recv(), Some(BusFrame::Lagged { missed: 6 }));
        let rest: Vec<_> = std::iter::from_fn(|| slow.live.try_recv())
            .map(|f| index(&item(f)))
            .collect();
        assert_eq!(rest, vec![6, 7, 8, 9]);

        // Once caught up, it gets the next items normally.
        bus.publish(event(10)).unwrap();
        assert_eq!(index(&item(slow.live.try_recv().unwrap())), 10);
    }

    /// C-26: the async receiver reports lag the same way.
    #[tokio::test]
    async fn c26_async_receiver_lags() {
        let bus = EventBus::with_config(BusConfig {
            history: 0,
            queue: 2,
        });
        let mut sub = bus.subscribe();
        for i in 0..5 {
            bus.publish(event(i)).unwrap();
        }
        assert_eq!(sub.live.recv().await, Some(BusFrame::Lagged { missed: 3 }));
        assert_eq!(index(&item(sub.live.recv().await.unwrap())), 3);
        assert_eq!(index(&item(sub.live.recv().await.unwrap())), 4);
        drop(bus);
        assert_eq!(sub.live.recv().await, None);
    }

    /// C-27: a subscriber with a 16,384-item queue receives all of 10,000
    /// events published in a burst, and the p95 latency from just before
    /// `publish` to receive is under 10 ms. Release builds only:
    /// `cargo test -p colmena-core --release -- --ignored c27`.
    #[test]
    #[ignore = "performance check, run in release: cargo test -p colmena-core --release -- --ignored c27"]
    fn c27_throughput() {
        const N: usize = 10_000;
        if cfg!(debug_assertions) {
            panic!("c27_throughput measures release performance; run it with --release");
        }
        let bus = EventBus::with_config(BusConfig {
            history: DEFAULT_HISTORY,
            queue: 16_384,
        });
        let mut sub = bus.subscribe();
        let items: Vec<_> = (0..N).map(event).collect();

        let receiver = std::thread::spawn(move || {
            let mut received = Vec::with_capacity(N);
            while received.len() < N {
                match sub.live.blocking_recv() {
                    Some(BusFrame::Item(item)) => {
                        let at = Instant::now();
                        assert_eq!(index(&item), received.len(), "out of order");
                        received.push(at);
                    }
                    other => panic!("expected an item, got {other:?}"),
                }
            }
            received
        });

        let mut sent = Vec::with_capacity(N);
        for item in items {
            sent.push(Instant::now());
            bus.publish(item).unwrap();
        }
        let received = receiver.join().unwrap();

        let mut latencies: Vec<Duration> = sent
            .iter()
            .zip(&received)
            .map(|(s, r)| r.saturating_duration_since(*s))
            .collect();
        latencies.sort();
        let p50 = latencies[N / 2];
        let p95 = latencies[N * 95 / 100];
        let max = latencies[N - 1];
        println!("c27_throughput: {N} events, p50 {p50:?}, p95 {p95:?}, max {max:?}");
        assert!(
            p95 < Duration::from_millis(10),
            "p95 {p95:?} is not under 10 ms"
        );
    }
}
