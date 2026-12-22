# Feature 006: plan

## Layout

```
adapters/acp/                      crate colmena-acp (library, no unsafe)
  src/wire.rs                      JSON-RPC and ACP v1 serde types (C-67)
  src/client.rs                    AcpClient over AsyncRead/AsyncWrite, limits, permissions (C-68 to C-70)
  src/map.rs                       SessionMapper: updates to Events, text rules, AcpOutput (C-71, C-72)
  src/session.rs                   profiles, process start and stop, AcpSession, AcpManager (C-73)
  src/bin/colmena-acp-fake.rs      fake agent, feature `fake-agent` only (C-74)
  tests/fixtures/*.jsonl           ACP lines from the protocol docs
  tests/fixtures/recorded/         real lines recorded from grok and opencode (C-74)
  tests/process.rs                 process tests, required-features fake-agent + fake-profile
apps/desktop/src-tauri/            AcpManager in AppState, acp_* commands, feature e2e-fake-acp (C-75)
apps/desktop/src/                  minimal agent panel (C-76)
tests/e2e/                         c77_acp_fake_session (C-77)
```

## API sketch

This is a guide, not a contract. Names may change in review, but the shape should stay.

```rust
pub struct AcpOptions { pub init_timeout: Duration /* 60 s */, pub client_version: String }

pub struct AcpClient { /* … */ }
impl AcpClient {
    /// Runs `initialize` then `session/new`. Notifications and permission
    /// requests arrive on the returned receiver (bounded, 1,024 items), in read
    /// order. The session task always drains it.
    pub async fn connect<R: AsyncRead + Unpin + Send + 'static, W: AsyncWrite + Unpin + Send + 'static>(
        reader: R, writer: W, cwd: &Path, options: AcpOptions,
    ) -> Result<(AcpClient, mpsc::Receiver<ClientEvent>), AcpError>;
    pub async fn prompt(&self, text: &str) -> Result<StopReason, AcpError>;
    pub async fn cancel(&self) -> Result<(), AcpError>;
    pub async fn answer_permission(&self, request: Uuid, option_id: &str) -> Result<(), AcpError>;
}

pub enum ClientEvent { Update(SessionUpdate), Permission(PermissionRequest), PermissionClosed { request: Uuid, outcome: PermissionOutcome }, Closed(AcpError) }

pub struct PermissionRequest { pub request: Uuid, pub tool_call_id: String, pub kind: ToolKind, pub title: String, pub options: Vec<PermissionOption> }

pub enum AcpError {
    UnsupportedVersion { agent: u16 }, Timeout, AuthRequired, Busy, CancelTimeout,
    UnknownOption, UnknownRequest, LineTooLong, TooManyBadLines, WriteTimeout,
    AgentExited { code: Option<i32> }, Rpc { code: i64 },
    AgentNotInstalled { program: String }, BadFolder(String), TooManySessions, Io(String),
}

pub trait SessionSink: Send + Sync + 'static {
    /// Must return at once and never block.
    fn event(&self, event: colmena_contracts::Event);
    fn output(&self, session: Uuid, output: AcpOutput);
}

pub struct AcpSession { /* … */ }
impl AcpSession {
    pub async fn start(profile: &Profile, folder: &Path, task: Option<TaskId>, sink: Arc<dyn SessionSink>) -> Result<AcpSession, AcpError>;
    pub fn id(&self) -> Uuid;
    pub async fn prompt(&self, text: &str) -> Result<(), AcpError>;  // reply via sink
    pub async fn cancel(&self) -> Result<(), AcpError>;
    pub async fn answer_permission(&self, request: Uuid, option_id: &str) -> Result<(), AcpError>;
    pub async fn stop(self);
}
```

`AcpManager` holds up to 8 `AcpSession`s by id, and lists the profiles with their `installed` state.

## Technical choices

- **In the app, not over IPC.** The adapter is a library that the Tauri app links, and it reaches the bus through `SessionSink`. It does not use feature 005's named pipe, for three reasons:
  - the app is the process that starts the agent, so a second process would only add another hop;
  - the pipe's `IpcClient` would need a third client kind, which is a contract change;
  - the crate stays free of `colmena-core`, so its tests need no bus.
- **Tokio.** It uses `process`, `io-util`, `sync`, `time` and `macros`. The app already runs tokio behind `tauri::async_runtime`.
- **Bounded line reader.** This is the same idea as C-44. It reads into a buffer with a cap, and stops at 4 MiB without allocating more.
- **No ACP SDK crate.** The protocol subset is small, and the official Rust crate pulls in more than we use and changes quickly. Our own serde types keep the limits and the privacy rules in one place. This can be revisited if the subset grows.
- **Killing the tree.** `taskkill.exe` is called by absolute path, so the adapter needs no `unsafe`.
  - **Known gap:** if the app itself crashes, its agents keep running.
  - **Follow-up:** a Job Object with kill-on-close fixes that. It needs Win32 `unsafe` code, so it would live in a small safe-wrapper crate under `core/`, owned by Claude, the way `colmena-ipc-client` does in feature 005. The adapter would depend on that crate and not on `colmena-core`. The adapter's API does not change.
- **New dependencies:**
  - `which` finds programs with `PATHEXT`;
  - `dunce` canonicalises paths without the `\\?\` prefix;
  - `uuid` with `v7` makes ids, as in the contracts.

## Root, workspace and CI

- **Exception for T1:** the T1 issue grants it one line in the root `Cargo.toml`, adding `"adapters/acp"` to `members`. Feature 005 T2 has the same exception.
- **Lockfile:** dependency changes go in `Cargo.lock`, and the PR lists each one.
- **Features declared early:** T1 declares the features `fake-agent` and `fake-profile` in `adapters/acp/Cargo.toml`. They are empty until T3 fills them in.
- **CI (orchestrator, after T1 merges):** the Windows workflow gets a step `cargo test -p colmena-acp --features fake-agent,fake-profile`, on a `claude/` branch. T3's PR then runs the process tests in CI. Workers' branches are never pushed to by the orchestrator.
- **CI (orchestrator, after T5):** the e2e build compiles the app with `--features e2e-fake-acp` and builds `colmena-acp-fake`. The tested binary then differs from a release build only in having the `fake` profile.

## Ownership and security

- T1 to T3 are the ACP adapter. Grok Build is the primary, followed by the `general_code` chain from `agents/team.yaml`.
  - On a quota failure, skip Cursor, because it shares Grok Build's `x_subscription` pool. The fallback is OpenCode.
  - The issues use the `grokbuild` label.
- Every PR for T1 to T3 **requires**:
  - the `security` label;
  - Grok Bot's review;
  - a Claude review of C-69 (no automatic allow), C-70 (limits), C-72 (privacy) and C-73 (process start).

  These PRs parse untrusted agent output and start processes. Grok Bot and Grok Build share a vendor, so the Claude review is the independent check.
- T4 is Cursor (`ui`).
- T5 is OpenCode. Copilot is skipped for e2e tests, as in features 001, 003 and 005, by David's instruction of 2026-12-21.
