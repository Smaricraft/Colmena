# Feature 003: plan

## Layout

```
core/src/bus.rs          EventBus, Subscription, BusItem re-export, Lagged handling
core/src/demo.rs         DemoAgents (seeded, paced)
contracts/src/bus.rs     BusItem { Event | Message }, BusFrame { Item | Lagged | SnapshotEnd }  (T1, Claude)
apps/desktop/src-tauri/  AppState { bus, demo }, subscribe_bus, set_demo
ui/shared/               @colmena/shared: bus client, store, hooks
apps/desktop/src/        Demo toggle + DebugList using @colmena/shared
tests/e2e/test/specs/    c32_demo_events.spec.ts
```

## Technical choices

- **Bus:** `tokio::sync::broadcast` handles lagging natively. It is not the only option: a `parking_lot` mutex with per-subscriber `VecDeque`s also works. T1 picks one and says why in the PR. The history ring buffer sits behind the same lock as the publish, so the snapshot and the live stream have no gap.
- **Runtime:** Tauri 2 already runs a tokio runtime. The core never depends on Tauri and never starts its own runtime: `DemoAgents::start` takes a `tokio::runtime::Handle`, which the app gets from `tauri::async_runtime`.
- **Demo randomness:** a small seeded PRNG (`rand_chacha`, or a hand-written xorshift to avoid the dependency).
- **UI:** Tauri `Channel<T>` for streaming. `@colmena/shared` depends on `@tauri-apps/api` only through an injected `invokeFn`, so it can be tested without Tauri.

## Ownership and order

| Task | Agent | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- |
| T1 | Claude | `core/`, `contracts/` (`BusItem`, `BusFrame`, `validate_*`) | C-23 to C-28 | #19 (feature 002) |
| T2 | Cursor | `apps/desktop/`, `ui/shared/` | C-29 to C-31 | T1 |
| T3 | OpenCode | `tests/e2e/` | C-32 | T2 |

T2 can be stacked on T1 (two PRs at most). T3 waits for T2 to merge.

## Risks

- **Slow webview:** if the webview is busy, the subscriber lags. The store must survive a `Lagged` notice; showing it in the UI can wait for feature 009.
- **CI timing:** C-27 runs in release mode only. C-32 uses a generous 5 s.
