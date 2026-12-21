//! Demo mode: four simulated agents that fill the bus (spec 003, C-28).
//!
//! An orchestrator hands tasks to three workers of different kinds. Each
//! round, one worker gets an `order`, reads, plans, edits and runs tests,
//! sometimes waits for a permission, fails and fixes, or asks a `question`
//! that the orchestrator answers with a `notice`, and finally answers the
//! order with a `delivery` whose `reply_to` is the order's id. Every
//! [`Activity`] and every [`MessageKind`] appears within the first three
//! rounds, well under 200 items.
//!
//! The script is deterministic for a given seed: the same seed gives the
//! same agents, activities, kinds and texts in the same order. Ids and
//! times are real (UUID v7 and the current time), so they differ per run.
//!
//! The core never starts a runtime of its own: [`DemoAgents::start`] takes a
//! [`tokio::runtime::Handle`], which the desktop app gets from Tauri. The
//! runtime must have its time driver enabled (`enable_time` or
//! `enable_all`), as Tauri's has.

use std::collections::VecDeque;
use std::time::Duration;

use colmena_contracts::{
    Activity, AgentKind, AgentRef, CriterionId, Event, EventId, EventKind, EventSource, Message,
    MessageId, MessageKind, TaskId, Timestamp, SCHEMA_VERSION,
};
use tokio::runtime::Handle;
use tokio::task::JoinHandle;
use tokio::time::MissedTickBehavior;

use crate::bus::{BusItem, EventBus};

/// Default seed of the demo script.
pub const DEFAULT_SEED: u64 = 0xC01E_3A00_0003;
/// Default time between two items: about 2 items per second.
pub const DEFAULT_PACE: Duration = Duration::from_millis(500);

/// Settings of [`DemoAgents`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DemoConfig {
    /// Seed of the script. The same seed gives the same script.
    pub seed: u64,
    /// Time between two published items. Zero publishes as fast as the
    /// runtime allows, yielding between items.
    pub pace: Duration,
}

impl Default for DemoConfig {
    fn default() -> Self {
        Self {
            seed: DEFAULT_SEED,
            pace: DEFAULT_PACE,
        }
    }
}

/// The running demo. Dropping it stops it too.
#[derive(Debug)]
pub struct DemoAgents {
    task: JoinHandle<()>,
}

impl DemoAgents {
    /// Starts the demo on `handle` with the default seed and pace.
    pub fn start(bus: EventBus, handle: Handle) -> Self {
        Self::start_with(bus, handle, DemoConfig::default())
    }

    /// Starts the demo on `handle` with `config`.
    pub fn start_with(bus: EventBus, handle: Handle, config: DemoConfig) -> Self {
        let task = handle.spawn(async move {
            let mut script = DemoScript::new(config.seed);
            if config.pace.is_zero() {
                loop {
                    publish(&bus, script.next_item());
                    tokio::task::yield_now().await;
                }
            }
            let mut ticker = tokio::time::interval(config.pace);
            ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
            loop {
                ticker.tick().await;
                publish(&bus, script.next_item());
            }
        });
        Self { task }
    }

    /// Stops the demo. No item is published once the task has seen the
    /// stop, which happens at its next await point. Calling it again does
    /// nothing.
    pub fn stop(&self) {
        self.task.abort();
    }

    /// Whether the demo task is still running.
    pub fn is_running(&self) -> bool {
        !self.task.is_finished()
    }
}

impl Drop for DemoAgents {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn publish(bus: &EventBus, item: BusItem) {
    // The script only builds valid items (`c28_demo_covers_all_activities`
    // checks it). If one ever is not, the bus refuses it and the demo goes on.
    let _ = bus.publish(item);
}

/// A simulated agent and, for workers, the task it works on.
struct Agent {
    id: &'static str,
    kind: AgentKind,
    name: &'static str,
    task: &'static str,
    branch: &'static str,
    criteria: &'static [&'static str],
    file: &'static str,
}

const ORCHESTRATOR: Agent = Agent {
    id: "demo-orchestrator",
    kind: AgentKind::ClaudeCode,
    name: "Orchestrator",
    task: "003",
    branch: "claude/event-bus",
    criteria: &["C-23"],
    file: "docs/specs/003-event-bus/tasks.md",
};

const WORKERS: [Agent; 3] = [
    Agent {
        id: "demo-cursor",
        kind: AgentKind::Cursor,
        name: "Cursor",
        task: "003-T2",
        branch: "cursor/bus-ui",
        criteria: &["C-29", "C-30", "C-31"],
        file: "ui/shared/src/store.ts",
    },
    Agent {
        id: "demo-opencode",
        kind: AgentKind::Opencode,
        name: "OpenCode",
        task: "003-T3",
        branch: "opencode/e2e-demo",
        criteria: &["C-32"],
        file: "tests/e2e/test/specs/c32_demo_events.spec.ts",
    },
    Agent {
        id: "demo-grok",
        kind: AgentKind::GrokBuild,
        name: "Grok Build",
        task: "005-T1",
        branch: "grokbuild/claude-hooks",
        criteria: &["C-40", "C-41"],
        file: "adapters/claude-hooks/src/main.rs",
    },
];

const FAILURES: [&str; 3] = [
    "2 tests failed: expected 3 rows, found 2",
    "build failed: missing import",
    "lint failed: unused variable",
];

const QUESTIONS: [&str; 3] = [
    "Should the list show the oldest item first?",
    "Is a 5 s timeout enough for CI?",
    "May I add a dev-dependency for this?",
];

const ANSWERS: [&str; 3] = [
    "Newest first, as in the spec.",
    "Yes, keep it generous.",
    "Yes, list it in the PR with its reason.",
];

/// The demo's script: an endless, deterministic sequence of valid items.
///
/// [`DemoAgents`] publishes it; it is public so tests and tools can read
/// the same sequence without a runtime.
pub struct DemoScript {
    rng: SplitMix64,
    round: u64,
    queue: VecDeque<BusItem>,
}

impl DemoScript {
    /// A script for `seed`.
    pub fn new(seed: u64) -> Self {
        Self {
            rng: SplitMix64(seed),
            round: 0,
            queue: VecDeque::new(),
        }
    }

    /// The next item, stamped with the current time.
    pub fn next_item(&mut self) -> BusItem {
        if self.queue.is_empty() {
            self.plan_round();
        }
        let mut item = self.queue.pop_front().expect("a round always has items");
        let now = Timestamp::now();
        match &mut item {
            BusItem::Event(e) => e.time = now,
            BusItem::Message(m) => m.time = now,
        }
        item
    }

    /// Queues one round: an order to one worker, its work and its delivery.
    fn plan_round(&mut self) {
        let r = self.round;
        self.round += 1;
        let worker = &WORKERS[(r % 3) as usize];
        let orch = &ORCHESTRATOR;
        // Each optional step is forced in some rounds, so all appear within
        // the first three, and also happens at random in others.
        let ask_permission = r.is_multiple_of(2) || self.rng.chance(3);
        let fail = r % 3 == 1 || self.rng.chance(4);
        let ask_question = r % 3 == 2 || self.rng.chance(4);
        let variant = self.rng.below(3);

        let mut q = Round {
            worker,
            items: Vec::new(),
        };

        q.event(
            orch,
            EventKind::Note,
            None,
            Activity::Planning,
            format!("Planning task {} for {}", worker.task, worker.name),
        );
        let order = q.message(
            orch,
            worker,
            MessageKind::Order,
            format!("Please do task {} on {}.", worker.task, worker.branch),
            None,
        );
        q.message_event(orch, &order, format!("Sent an order to {}", worker.name));

        q.event(
            worker,
            EventKind::ToolStarted,
            Some("Read"),
            Activity::Reading,
            format!("Reading {}", worker.file),
        );
        q.event(
            worker,
            EventKind::Note,
            None,
            Activity::Planning,
            format!("Planning the change for {}", criteria_text(worker)),
        );
        q.event(
            worker,
            EventKind::ToolStarted,
            Some("Edit"),
            Activity::Editing,
            format!("Editing {}", worker.file),
        );
        if ask_permission {
            q.event(
                worker,
                EventKind::PermissionRequested,
                Some("Bash"),
                Activity::WaitingPermission,
                "Asking permission to run the tests".to_owned(),
            );
            q.event(
                worker,
                EventKind::PermissionResolved,
                Some("Bash"),
                Activity::Running,
                "Permission granted".to_owned(),
            );
        }
        q.event(
            worker,
            EventKind::ToolStarted,
            Some("Bash"),
            Activity::Running,
            "Running the tests".to_owned(),
        );
        if fail {
            q.event(
                worker,
                EventKind::Error,
                Some("Bash"),
                Activity::Failed,
                FAILURES[variant].to_owned(),
            );
            q.event(
                worker,
                EventKind::ToolStarted,
                Some("Edit"),
                Activity::Editing,
                format!("Fixing {}", worker.file),
            );
            q.event(
                worker,
                EventKind::ToolFinished,
                Some("Bash"),
                Activity::Running,
                "Tests pass".to_owned(),
            );
        }
        if ask_question {
            let question = q.message(
                worker,
                orch,
                MessageKind::Question,
                QUESTIONS[variant].to_owned(),
                None,
            );
            q.message_event(worker, &question, "Asked the orchestrator".to_owned());
            let answer = q.message(
                orch,
                worker,
                MessageKind::Notice,
                ANSWERS[variant].to_owned(),
                Some(question.id.clone()),
            );
            q.message_event(orch, &answer, format!("Answered {}", worker.name));
        }
        let delivery = q.message(
            worker,
            orch,
            MessageKind::Delivery,
            format!("Task {} is done; the PR is open.", worker.task),
            Some(order.id.clone()),
        );
        q.message_event(worker, &delivery, "Delivered the task".to_owned());
        q.event(
            worker,
            EventKind::Note,
            None,
            Activity::Idle,
            "Waiting for the next order".to_owned(),
        );
        q.event(
            orch,
            EventKind::ToolStarted,
            Some("Read"),
            Activity::Reading,
            format!("Reviewing the delivery of {}", worker.name),
        );
        q.event(
            orch,
            EventKind::Note,
            None,
            Activity::Idle,
            "Review done".to_owned(),
        );

        self.queue.extend(q.items);
    }
}

/// Builds one round's items. Every item carries the worker's task, branch
/// and criteria, since the whole round is about that task.
struct Round<'a> {
    worker: &'a Agent,
    items: Vec<BusItem>,
}

impl Round<'_> {
    fn event(
        &mut self,
        agent: &Agent,
        kind: EventKind,
        tool: Option<&str>,
        activity: Activity,
        text: String,
    ) {
        let event = self.base_event(agent, kind, tool, activity, text);
        self.items.push(BusItem::Event(event));
    }

    /// The `message` event of the sender of `m`.
    fn message_event(&mut self, agent: &Agent, m: &Message, text: String) {
        let mut event =
            self.base_event(agent, EventKind::Message, None, Activity::Delegating, text);
        event.message = Some(m.id.clone());
        self.items.push(BusItem::Event(event));
    }

    fn base_event(
        &self,
        agent: &Agent,
        kind: EventKind,
        tool: Option<&str>,
        activity: Activity,
        text: String,
    ) -> Event {
        let w = self.worker;
        Event {
            v: SCHEMA_VERSION,
            id: EventId::new(),
            time: Timestamp::now(),
            agent: AgentRef {
                id: agent.id.to_owned(),
                kind: agent.kind,
                name: agent.name.to_owned(),
            },
            parent_agent: None,
            source: EventSource::Demo,
            kind,
            tool: tool.map(str::to_owned),
            activity,
            text,
            task: Some(task_id(w)),
            branch: Some(w.branch.to_owned()),
            worktree: Some(format!("{}-worktree", agent.id)),
            criteria: criteria(w),
            message: None,
        }
    }

    fn message(
        &mut self,
        from: &Agent,
        to: &Agent,
        kind: MessageKind,
        text: String,
        reply_to: Option<MessageId>,
    ) -> Message {
        let w = self.worker;
        let message = Message {
            v: SCHEMA_VERSION,
            id: MessageId::new(),
            time: Timestamp::now(),
            from: from.id.to_owned(),
            to: to.id.to_owned(),
            kind,
            text,
            task: Some(task_id(w)),
            branch: Some(w.branch.to_owned()),
            criteria: criteria(w),
            reply_to,
        };
        self.items.push(BusItem::Message(message.clone()));
        message
    }
}

fn task_id(agent: &Agent) -> TaskId {
    TaskId::parse(agent.task).expect("demo task ids are valid")
}

fn criteria(agent: &Agent) -> Vec<CriterionId> {
    agent
        .criteria
        .iter()
        .map(|c| CriterionId::parse(c).expect("demo criterion ids are valid"))
        .collect()
}

fn criteria_text(agent: &Agent) -> String {
    agent.criteria.join(", ")
}

/// SplitMix64: a tiny, well-known seeded generator. Good enough to vary a
/// demo, and it avoids a dependency.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number in `0..n`.
    fn below(&mut self, n: u64) -> usize {
        (self.next() % n) as usize
    }

    /// True about once in `n` calls.
    fn chance(&mut self, n: u64) -> bool {
        self.next().is_multiple_of(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bus::{BusConfig, BusFrame};
    use std::collections::{HashMap, HashSet};

    /// What identifies an item apart from its ids and time.
    fn shape(item: &BusItem) -> String {
        match item {
            BusItem::Event(e) => format!("{} {:?} {:?} {}", e.agent.id, e.kind, e.activity, e.text),
            BusItem::Message(m) => format!("{}>{} {:?} {}", m.from, m.to, m.kind, m.text),
        }
    }

    /// C-28: at a fast pace, the running demo publishes, within 200 items,
    /// every `Activity` and every `MessageKind`, from an orchestrator and
    /// three workers of different kinds, with `source` `demo`, task, branch
    /// and criteria on every event, and a delivery answering each order.
    /// Every item passes validation, and `stop` stops it.
    #[test]
    fn c28_demo_covers_all_activities() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let bus = EventBus::with_config(BusConfig::default());
        let mut sub = bus.subscribe();
        let demo = DemoAgents::start_with(
            bus.clone(),
            rt.handle().clone(),
            DemoConfig {
                seed: DEFAULT_SEED,
                pace: Duration::from_millis(1),
            },
        );
        assert!(demo.is_running());

        let items: Vec<BusItem> = rt.block_on(async {
            tokio::time::timeout(Duration::from_secs(30), async {
                let mut items = Vec::new();
                while items.len() < 200 {
                    match sub.live.recv().await {
                        Some(BusFrame::Item(item)) => items.push(item),
                        other => panic!("unexpected frame {other:?}"),
                    }
                }
                items
            })
            .await
            .expect("the demo did not publish 200 items in 30 s")
        });

        // The bus only delivers valid items, and the script is the same one
        // the test can rebuild: nothing was refused on the way.
        let mut script = DemoScript::new(DEFAULT_SEED);
        for item in &items {
            item.validate().unwrap();
            assert_eq!(shape(item), shape(&script.next_item()));
        }

        let mut activities = HashSet::new();
        let mut message_kinds = HashSet::new();
        let mut agents: HashMap<String, AgentKind> = HashMap::new();
        let mut orders: HashMap<String, String> = HashMap::new();
        let mut deliveries = 0;
        for item in &items {
            match item {
                BusItem::Event(e) => {
                    activities.insert(e.activity);
                    agents.insert(e.agent.id.clone(), e.agent.kind);
                    assert_eq!(e.source, EventSource::Demo);
                    assert!(e.task.is_some() && e.branch.is_some(), "{e:?}");
                    assert!(!e.criteria.is_empty(), "{e:?}");
                }
                BusItem::Message(m) => {
                    message_kinds.insert(m.kind);
                    assert!(m.task.is_some() && !m.criteria.is_empty(), "{m:?}");
                    match m.kind {
                        MessageKind::Order => {
                            assert_eq!(m.from, ORCHESTRATOR.id);
                            orders.insert(m.id.to_string(), m.to.clone());
                        }
                        MessageKind::Delivery => {
                            let order = m.reply_to.as_ref().expect("a delivery has reply_to");
                            assert_eq!(orders.get(order.as_str()), Some(&m.from));
                            assert_eq!(m.to, ORCHESTRATOR.id);
                            deliveries += 1;
                        }
                        _ => {}
                    }
                }
            }
        }
        for activity in Activity::ALL {
            assert!(activities.contains(&activity), "{activity:?} missing");
        }
        for kind in MessageKind::ALL {
            assert!(message_kinds.contains(&kind), "{kind:?} missing");
        }
        assert_eq!(agents.len(), 4, "{agents:?}");
        assert_eq!(agents[ORCHESTRATOR.id], AgentKind::ClaudeCode);
        let worker_kinds: HashSet<_> = WORKERS.iter().map(|w| agents[w.id]).collect();
        assert_eq!(worker_kinds.len(), 3);
        assert!(deliveries >= 3);

        demo.stop();
        demo.stop();
        rt.block_on(async {
            tokio::time::timeout(Duration::from_secs(5), async {
                while demo.is_running() {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            })
            .await
            .expect("the demo did not stop");
        });
        let len = bus.history_len();
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(bus.history_len(), len, "the demo published after stop");
    }

    /// C-28: the script is valid far beyond the first rounds, and the same
    /// seed gives the same script while another seed differs.
    #[test]
    fn c28_script_is_deterministic_and_valid() {
        let shapes = |seed| {
            let mut script = DemoScript::new(seed);
            (0..2_000)
                .map(|_| {
                    let item = script.next_item();
                    item.validate().unwrap();
                    shape(&item)
                })
                .collect::<Vec<_>>()
        };
        let a = shapes(DEFAULT_SEED);
        assert_eq!(a, shapes(DEFAULT_SEED));
        assert_ne!(a, shapes(DEFAULT_SEED + 1));
        assert_eq!(DemoConfig::default().pace, Duration::from_millis(500));
    }

    /// C-28: `start` uses the default pace (about 2 items per second) and
    /// dropping the demo stops it.
    #[test]
    fn c28_default_pace_and_drop_stops() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let bus = EventBus::new();
        let demo = DemoAgents::start(bus.clone(), rt.handle().clone());
        // The first item is immediate, the next one 500 ms later.
        rt.block_on(async { tokio::time::sleep(Duration::from_millis(1_200)).await });
        let n = bus.history_len();
        assert!((2..=4).contains(&n), "{n} items in 1.2 s");
        drop(demo);
        rt.block_on(async { tokio::time::sleep(Duration::from_millis(700)).await });
        assert_eq!(bus.history_len(), n);
    }
}
