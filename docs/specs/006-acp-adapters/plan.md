# Feature 006: plan

## Layout

```
adapters/acp/                      crate colmena-acp (library, no unsafe)
  src/wire.rs                      JSON-RPC and ACP v1 serde types (C-67)
  src/client.rs                    AcpClient over AsyncRead/AsyncWrite, limits, permissions (C-68 to C-70)
  src/map.rs                       SessionMapper: updates to Events, text rules, AcpOutput (C-71, C-72)
  src/session.rs                   profiles, process start and stop, AcpSession, AcpManager (C-73)
  src/bin/colmena-acp-fake.rs      fake agent, feature `fake-agent` only (C-74)
  tests/fixtures/*.jsonl           ACP lines taken from the protocol docs
apps/desktop/src-tauri/            AcpManager in AppState, acp_* commands (C-75)
apps/desktop/src/                  minimal agent panel (C-76)
tests/e2e/                         c77_acp_fake_session (C-77)
```

## Technical choices

- **In the app, not over IPC.** The adapter is a library that the Tauri app links, and it talks to the bus through a small `SessionSink` trait: `event(Event)` and `output(session, AcpOutput)`. It does not go through the named pipe of feature 005.
  - The app is the process that starts the agent, so a second process would add nothing but another hop.
  - The pipe's `IpcClient` would need a third client kind, which is a contract change.
  - The crate stays free of `colmena-core`, so its tests need no bus.
- **Tokio.** `tokio::process`, `io-util`, `sync`, `time` and `macros`. The app already runs tokio behind `tauri::async_runtime`.
- **Bounded line reader.** The same idea as C-44: read into a buffer with a cap, and stop at 4 MiB without allocating more.
- **No ACP SDK crate.** The protocol subset is small, and the official Rust crate pulls in more than we use and changes quickly. Our own serde types keep the limits and the privacy rules in one place. This can be revisited if the subset grows.
- **Killing the tree.** `taskkill /T /F` on Windows needs no `unsafe`. A Job Object would be more exact, but it needs Win32 code. That code would belong in `core/` (Claude), and can replace `taskkill` later without changing the adapter's API.
- **`which`** is a new dependency, used to find the programs with `PATHEXT`. `uuid` with `v7` is needed for ids, as in the contracts.

## Root and workspace

- **Exception for T1:** the T1 issue grants it one line in the root `Cargo.toml`, adding `"adapters/acp"` to `members`. Feature 005 T2 has the same exception.
- Dependency changes go in `Cargo.lock` and are listed in the PR.

## Ownership and security

- T1 and T2 are the ACP adapter: Grok Build first, then the `general_code` chain.
- Their PRs **require**:
  - the `security` label;
  - Grok Bot's review;
  - a Claude review of C-69 (no automatic allow), C-70 (limits) and C-72 (privacy).

  This is because they parse untrusted agent output and start processes.
- T3 is Cursor (`ui`), and T4 is OpenCode (`tests`).
