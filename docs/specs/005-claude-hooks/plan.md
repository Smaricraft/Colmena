# Feature 005: plan

## Layout

```
contracts/src/ipc.rs                 IpcHello, IpcClient, IpcWelcome, parse_ipc_hello (C-41)
core/src/ipc/mod.rs                  IpcServer, IpcError, PipeName, limits (C-42, C-44, C-45)
core/src/ipc/windows.rs              server pipe creation: DACL, FIRST_PIPE_INSTANCE, REJECT_REMOTE_CLIENTS
core/ipc-client/                     crate colmena-ipc-client: synchronous client, server SID check (C-43)
adapters/claude-hooks/               crate colmena-claude-hooks, binary colmena-hook (C-46 to C-50)
  src/main.rs                        worker thread, budget, exit 0, panic hook, print-settings
  src/map.rs                         hook JSON to Event mapping, text summaries (C-46, C-47)
  tests/fixtures/*.json              one fixture per hook and per tool_input key
apps/desktop/src-tauri/              start the server, ipc_status command (C-51)
tests/e2e/                           c52_hook_event_visible (C-52)
```

## Technical choices

- **Server.** It uses `tokio::net::windows::named_pipe::ServerOptions`:
  - `first_pipe_instance(true)` on the first instance only;
  - `reject_remote_clients(true)` and `max_instances(64)` on every instance;
  - the DACL goes through `create_with_security_attributes_raw`, with a descriptor for the current user's SID built with `windows-sys`.
  - Decision 0001 suggested `interprocess`. Tokio's pipes fit better, because the core already runs tokio for the bus. Decision 0001 left this choice to this feature.
- **Client in its own crate.** `colmena-ipc-client` lives under `core/`, so all `unsafe` Win32 code stays in code owned by Claude:
  - `CreateFileW` with SQOS identification;
  - `WaitNamedPipeW`;
  - `GetNamedPipeServerProcessId`;
  - `OpenProcessToken` and the token user SID.

  The hook crate has no `unsafe` code and does not use tokio, so it starts fast.
- **Streaming stdin.** `serde_json::Deserializer::from_reader` over a `Read::take(16 MiB)`, into a struct that skips the large fields with `IgnoredAny`.
- **URL host.** The `url` crate, in the hook crate only.
- **Branch from HEAD.** It reads files only, as C-46 says: a few lines, with no git process and no git library.

## Root and workspace

- T1 adds the `core/ipc-client` member and the `windows-sys` workspace dependency to the root `Cargo.toml`. Root files are Claude's, and T1 is Claude's.
- **Exception for T2:** the T2 issue grants it one line in the root `Cargo.toml`, adding `"adapters/claude-hooks"` to `members`. Feature 001 T2 had the same exception. A glob cannot be used while the folder does not exist.

## Ownership and security

- T1 changes `contracts/` and `core/`, which is Claude's code. Its PR gets the `security` label and Grok Bot's review, for the pipe ACLs, the client's SID check and the `unsafe` code.
- T2 is the hooks adapter: Grok Build first, then the `general_code` chain. Its PR also **requires** the `security` label, Grok Bot's review and a Claude review of the privacy code (C-47), because it handles untrusted hook input.
