# Feature 005: plan

## Layout

```
contracts/src/ipc.rs                 IpcHello, IpcClient, IpcWelcome, parse_ipc_hello (C-41)
core/src/ipc/mod.rs                  IpcServer, IpcError, limits (C-42 to C-45)
core/src/ipc/windows.rs              named pipe creation: DACL, FIRST_PIPE_INSTANCE, REJECT_REMOTE_CLIENTS
adapters/claude-hooks/               crate colmena-claude-hooks, binary colmena-hook (C-46 to C-50)
  src/main.rs                        stdin, time budget, exit 0, print-settings
  src/map.rs                         hook JSON to Event mapping, text summaries (C-46, C-47)
  src/pipe.rs                        client: connect, hello, write, budget
  tests/fixtures/*.json              one fixture per hook
apps/desktop/src-tauri/              start the server, ipc_status command (C-51)
tests/e2e/                           c52_hook_event_visible (C-52)
```

## Technical choices

- **The server uses `tokio::net::windows::named_pipe`.** It sets `first_pipe_instance(true)` and `reject_remote_clients(true)`. The DACL goes through `create_with_security_attributes_raw`, with a security descriptor built from the current user's SID through the `windows-sys` crate. This needs `unsafe`, which stays inside `core/src/ipc/windows.rs` with a `// SAFETY:` comment on every block.
  - Decision 0001 suggested the `interprocess` crate. Tokio's own named pipes fit better, because the core already uses tokio for the bus (feature 003) and the server needs async with limits. That is the confirmation or replacement the decision left to this feature.
- **The client is synchronous.** `colmena-hook` opens the pipe with `std::fs::OpenOptions` and does no async at all. It has no tokio, so it starts fast and its binary stays small. Its whole 200 ms budget is measured with `std::time::Instant`. On a busy pipe, it uses `WaitNamedPipeW` with a timeout set to the remaining budget.
- **Where the hook gets its types:** `colmena-hook` depends on `colmena-contracts` only, for `Event` and `IpcHello`, and not on `colmena-core`.
- **Branch from HEAD:** the binary reads files only, as C-46 describes. A few lines, with no git process and no git library.

## Root and workspace

- T2 may add `"adapters/claude-hooks"` to `members` in the root `Cargo.toml`. This is a one-line root exception, granted here, like the one in feature 001 T2.
- `windows-sys` goes in `[workspace.dependencies]`. T1 makes that change, and it is a root dependency entry only.

## Ownership and security

- T1 changes `contracts/` and `core/`, so it is Claude's. Its PR gets the `security` label and Grok Bot's review, because of the pipe ACLs and the `unsafe` code.
- T2 is the hooks adapter: Grok Build is primary, then the `general_code` chain. The `security` label is recommended, because it handles untrusted hook input, but it is not required: the crate is outside `core/` and `contracts/`.
