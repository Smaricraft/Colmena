# Feature 003: Event bus, channel to the UI and demo mode

- **Status:** Ready, but its tasks start only after feature 002 (#19) is merged
- **Stories:** US-02, US-13
- **Decisions:** 0002 (contracts generated from Rust), 0003 (event and message format v1). Decision 0001 (local IPC channel) is not part of this feature: hooks arrive in feature 005.

## Summary

The core gets an in-memory bus that carries the validated `Event` and `Message` types from feature 002. The desktop app streams the bus to the UI. A demo mode fills the bus with simulated agents, so the app shows something with nothing connected. This is the first time data moves end to end: core → Tauri → React.

Out of this feature: persistence, the IPC channel, real agents and the timeline and world views. The UI here is a minimal debug list that proves the pipe works.

## Acceptance criteria

Criterion ids continue from feature 002. Every criterion needs a test whose name or doc comment contains its id.

### T1: core (`core/`), Claude

- **C-23:** `colmena_core::bus::EventBus` publishes `BusItem`, an enum with `Event(Event)` and `Message(Message)`, to any number of subscribers. It is thread-safe and cloneable, and `publish` never blocks.
  - Test `c23_fan_out`: three subscribers each receive the same 100 items, in publish order.
- **C-24:** Every published item is validated with the feature 002 rules. Invalid items are rejected with the contract error and are not delivered.
  - Test `c24_rejects_invalid`.
- **C-25:** The bus keeps the last N items in memory (default 10,000, configurable) and gives a new subscriber a snapshot of that history, followed by live items, with no gap and no duplicate.
  - Test `c25_snapshot_then_live`, which publishes while a subscriber joins.
- **C-26:** A slow subscriber never slows down the publisher or the other subscribers. When its queue (default 1,024) is full, the oldest items it has not read are dropped. It then receives one `Lagged { missed: u64 }` notice before the next item.
  - Test `c26_slow_subscriber_lags`.
- **C-27:** Throughput and latency: in a release-mode test, 10,000 events published as fast as possible reach a subscriber that keeps up, all of them, and the p95 latency from publish to receive is under 10 ms.
  - The test `c27_throughput` is marked `#[ignore]` for debug runs, and CI runs it with `cargo test --release -- --ignored c27`.
- **C-28:** `colmena_core::demo::DemoAgents` simulates 4 agents with a deterministic seed:
  - an orchestrator and three workers of different `AgentKind`s;
  - they cycle through every `Activity`;
  - the orchestrator sends `order` messages and each worker answers with a `delivery` (`reply_to` set);
  - events carry task, branch and `C-XX` criteria;
  - `source` is `demo`, with a configurable pace (default about 2 items per second).

  `start(bus)` and `stop()` control it.
  - Test `c28_demo_covers_all_activities`: with a fast pace, every `Activity` and every `MessageKind` appear within 200 items, and every item passes validation.

### T2: desktop app (`apps/desktop/`, `ui/shared/`), Cursor

The Tauri command signatures are fixed by Claude under decision 0002. Write them exactly like this:

```rust
#[tauri::command]
fn subscribe_bus(state: tauri::State<'_, AppState>, on_item: tauri::ipc::Channel<colmena_contracts::BusItem>) -> Result<(), String>;
#[tauri::command]
fn set_demo(state: tauri::State<'_, AppState>, enabled: bool) -> Result<(), String>;
```

`BusItem`, and the `Lagged` notice inside it, are exported from `colmena-contracts` by T1, so the UI gets generated TypeScript for them.

- **C-29:** The app creates one `EventBus` at start-up and keeps it in Tauri state. `subscribe_bus` streams the history snapshot first, then the live items, over a Tauri channel. Demo mode starts on its own when the environment variable `COLMENA_DEMO=1` is set, and it can be toggled with `set_demo`.
  - The C-08 capability test is updated to allow exactly the two new commands, and nothing else.
  - Rust tests `c29_subscribe_streams_snapshot_then_live` and `c29_set_demo_toggles`.
- **C-30:** `ui/shared/` is the pnpm package `@colmena/shared`. It contains `createBusClient(invokeFn)`, which subscribes once and keeps the last 1,000 items in a small store (Zustand or plain React context; the PR says which and why). It exposes the hooks `useBusItems()` and `useAgents()`, where `useAgents` gives the latest `Activity` per agent id. It uses only the generated contract types.
  - Vitest tests `c30_store_keeps_last_1000` and `c30_use_agents_latest_activity`, with a mocked channel.
- **C-31:** The desktop UI shows, under the version line, a "Demo" toggle and a debug list of the latest 50 items. Each row shows the time, the agent name, the activity or message kind, and the text.
  - Vitest test `c31_debug_list_renders_items`.

### T3: end-to-end (`tests/e2e/`), OpenCode

- **C-32:** `c32_demo_events_visible`: the app is started with `COLMENA_DEMO=1`, and within 5 seconds at least 3 rows from at least 2 different agents are visible in the debug list.

## Out of scope

- Persistence (SQLite) and replay across restarts.
- The IPC channel of decision 0001, and hooks: feature 005.
- The timeline, office and world views: features 009 and 012.
- Alerts: feature 010.
