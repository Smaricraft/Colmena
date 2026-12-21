# Feature 003: Event bus, channel to the UI and demo mode

- **Status:** Ready, but its tasks start only after feature 002 (#19) is merged
- **Stories:** US-02, US-13
- **Decisions:** 0002 (contracts generated from Rust), 0003 (event and message format v1). Decision 0001 (local IPC channel) is not part of this feature: hooks arrive in feature 005.

## Summary

The core gets an in-memory bus that carries the validated `Event` and `Message` types from feature 002. The desktop app streams the bus to the UI. A demo mode fills the bus with simulated agents, so the app shows something with nothing connected. This is the first time data moves end to end: core → Tauri → React.

Out of this feature: persistence, the IPC channel, real agents and the timeline and world views. The UI here is a minimal debug list that proves the pipe works.

## Acceptance criteria

Criterion ids continue from feature 002. Every criterion needs a test whose name or doc comment contains its id.

### T1: contracts and core (`contracts/`, `core/`), Claude

- **C-23:** Two items go in `contracts/`, both with generated TypeScript and JSON Schema and with the drift and orphan tests of feature 002:
  - `BusItem`: `Event(Event)` or `Message(Message)`. It is what can be published.
  - `BusFrame`: `Item(BusItem)`, `Lagged { missed: u64 }` or `SnapshotEnd`. It is what a subscriber receives on the wire.

  `colmena-contracts` exposes `validate_event(&Event)` and `validate_message(&Message)`, with the C-16 rules on already-built values. `parse_*` uses them too.
  - Tests `c23_bus_frame_round_trip` and `c23_validate_matches_parse`.
- **C-24:** `colmena_core::bus::EventBus` is `Clone + Send + Sync`. `publish(item: BusItem) -> Result<(), ContractError>` validates the item first, and an invalid item is returned as an error and never delivered. `publish` never blocks on subscribers.
  - Tests `c24_rejects_invalid` and `c24_fan_out`: three subscribers each receive the same 100 items, in publish order.
- **C-25:** The bus keeps the last N items (default 10,000, configurable). `subscribe()` returns a `Subscription` with:
  - `snapshot: Vec<BusItem>`, the current history. It is not limited by the live queue;
  - a live receiver.

  Both are taken under the same lock as `publish`, so the handover has no gap and no duplicate.
  - Test `c25_snapshot_then_live`: one thread publishes 5,000 items while another subscribes. Snapshot plus live must equal the published sequence exactly.
- **C-26:** Each live receiver has a bounded queue (default 1,024, configurable). A slow subscriber never slows the publisher or the others. When its queue overflows, the oldest unread items are dropped, and it gets one `Lagged { missed }` before the next item. `tokio::sync::broadcast` gives this behaviour.
  - Test `c26_slow_subscriber_lags`.
- **C-27:** Release-mode performance. A subscriber with a 16,384-item queue receives all of 10,000 events published in a burst. The p95 latency, measured per item with `std::time::Instant` from just before `publish` to receive, is under 10 ms on the CI runner (`windows-latest`).
  - Test `c27_throughput` is `#[ignore]` in debug builds. CI runs `cargo test --release -p colmena-core -- --ignored c27`.
- **C-28:** `colmena_core::demo::DemoAgents` simulates 4 agents with a deterministic seed:
  - an orchestrator and three workers of different `AgentKind`s;
  - they cycle through every `Activity`;
  - the orchestrator sends `order` messages, and each worker answers with a `delivery` (`reply_to` set);
  - events carry task, branch and `C-XX` criteria;
  - `source` is `demo`, at a configurable pace (default about 2 items per second).

  `start(bus, handle: tokio::runtime::Handle)` and `stop()` control it. The core never depends on Tauri.
  - Test `c28_demo_covers_all_activities`: at a fast pace, every `Activity` and every `MessageKind` appear within 200 items, and every item passes validation.

### T2: desktop app (`apps/desktop/`, `ui/shared/`), Cursor

The Tauri command signatures are fixed by Claude under decision 0002. Write them exactly like this:

```rust
#[tauri::command]
async fn subscribe_bus(state: tauri::State<'_, AppState>, on_frame: tauri::ipc::Channel<colmena_contracts::BusFrame>) -> Result<(), String>;
#[tauri::command]
async fn set_demo(state: tauri::State<'_, AppState>, enabled: bool) -> Result<(), String>;
```

- **C-29:** The app creates one `EventBus` at start-up and keeps it in `AppState`.
  - `subscribe_bus` sends each snapshot item as `Item`, then one `SnapshotEnd`, then the live items, forwarding `Lagged` notices.
  - Demo mode starts on its own when `COLMENA_DEMO=1` is set, and `set_demo` toggles it.
  - The logic lives in plain functions that take a sender closure, so they can be tested without a running app. Tests can build a channel with `tauri::ipc::Channel::new(...)`.
  - Add `permissions/allow-subscribe-bus.toml` and `permissions/allow-set-demo.toml` following `allow-app-info.toml`, and grant them in `capabilities/default.json`. The C-08 allow-list becomes exactly `allow-app-info`, `allow-subscribe-bus`, `allow-set-demo` and the existing `core:*:default` entries.
  - Rust tests `c29_subscribe_streams_snapshot_then_live` and `c29_set_demo_toggles`.
- **C-30:** T2 creates `ui/shared/`: the pnpm package `@colmena/shared`, with its own `package.json`, `tsconfig.json`, Vitest config and `lint` and `test` scripts. No root change is needed, because `ui/*` is already in the workspace.
  - It contains `createBusClient(invokeFn)`, which subscribes once and keeps the last 1,000 items. `Lagged` and `SnapshotEnd` are handled without crashing.
  - It exposes `useBusItems()` and `useAgents()`, the latest `Activity` per agent id.
  - It uses only the generated contract types.
  - Vitest tests `c30_store_keeps_last_1000`, `c30_handles_lagged` and `c30_use_agents_latest_activity`, with a mocked invoke and channel.
- **C-31:** Under the version line, the desktop UI shows:
  - a "Demo" toggle, `data-testid="demo-toggle"`;
  - a debug list of the latest 50 items, `data-testid="bus-list"`. Each row has `data-testid="bus-row"` and `data-agent-id`, and shows the time, the agent name, the activity or message kind, and the text.
  - Vitest test `c31_debug_list_renders_items`.

### T3: end-to-end (`tests/e2e/`), OpenCode

- **C-32:** Test `c32_demo_events_visible`: the app starts with `COLMENA_DEMO=1`. Within 5 seconds, at least 3 `bus-row` elements with at least 2 different `data-agent-id` values are visible.

## Out of scope

- Persistence (SQLite) and replay across restarts.
- The IPC channel of decision 0001, and hooks: feature 005.
- The timeline, office and world views: features 009 and 012.
- Alerts: feature 010.
