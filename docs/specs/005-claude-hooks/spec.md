# Feature 005: Claude Code hooks and the local IPC channel

- **Status:**
  - T1 and T2 are ready once feature 002 (contracts) and feature 003 T1 (event bus) are merged.
  - T3 and T4 also need feature 003 T2, which adds `subscribe_bus` and the `bus-row` UI.
- **Stories:** US-02
- **Decisions:** 0001 (local IPC channel), which this spec refines on pipe naming and client checks, and 0003 (event format).

## Summary

This is the first real agent in Colmena. Claude Code runs the small `colmena-hook` binary on each hook. The binary turns the hook's JSON into a contract `Event` and sends it through the core's named pipe. The core validates the event and publishes it on the event bus, so it appears in the UI just like the demo events.

The rules that matter most:
- a hook must never slow Claude Code down or break it;
- an event never carries file contents, prompts, full commands or URLs;
- the hook only ever talks to a pipe server run by the same user.

## Trust model

- **Pipe server and clients:** the same Windows user. The pipe is protected against other users, both when they try to connect and when they try to squat the name first. It is not protected against other processes of the same user, so any of them could forge an `agent.id`. That limit is accepted in v1.
- **Hook input:** untrusted text. It is parsed defensively, and only the fields listed in C-46 and C-47 are used.

## Acceptance criteria

Criterion ids continue from feature 004. Every criterion needs a test whose name or doc comment contains its id.

### Contracts (T1)

- **C-41:** `contracts/` gains the IPC handshake types, with generated TypeScript and JSON Schema, and with the drift and orphan tests of feature 002.
  - `IpcHello { v: u32, client: IpcClient, client_version: String }`. `IpcClient` is `hook`, `mcp` or `unknown`, and `unknown` is the `#[serde(other)]` fallback. `client_version` is 1 to 64 characters, with no control characters.
  - `IpcWelcome { v: u32, ok: bool, reason: Option<String> }`. `reason` is at most 200 characters.
  - `parse_ipc_hello` follows the same version-first rule as C-17.
  - Tests: `c41_hello_round_trip`, `c41_hello_rejects_other_major`, `c41_unknown_client_falls_back`.

### Core IPC server and client (T1)

- **C-42: Pipe server.** `colmena_core::ipc::IpcServer::start(bus: EventBus, handle: tokio::runtime::Handle, name: Option<PipeName>) -> Result<IpcServer, IpcError>` listens on a Windows named pipe.
  - **`PipeName`:** a short name of 1 to 64 characters from `[a-z0-9-]`. The full path is always `\\.\pipe\<name>`.
  - **Default name:** `colmena-<user>-<sidhash>`, where:
    - `<user>` is the user name from `GetUserNameW`, lowercased, with every character outside `[a-z0-9-]` turned into `-`, and cut to 16 characters;
    - `<sidhash>` is the first 8 hex digits of the FNV-1a 64-bit hash of the current user's SID string.
    - The hash keeps two users whose names sanitise to the same text from colliding.
  - **Overrides:** the `COLMENA_PIPE` environment variable and the `name` argument both override the default. They must be a valid `PipeName`; an invalid value gives `InvalidPipeName`.
  - **Pipe security:**
    - the first instance is created with `FILE_FLAG_FIRST_PIPE_INSTANCE`, so a second server on the same name gets `AlreadyRunning`. Later instances are created without it;
    - every instance uses `PIPE_REJECT_REMOTE_CLIENTS`, `max_instances` 97 (feature 008, C-156: 64 hook connections, 16 switchboard requests, and slack for connections still in their handshake), and a DACL that grants access only to the current user's SID.
  - **Stopping:** `stop()`, or dropping the server, closes every instance. A new server can then start on the same name.
  - **Other systems:** non-Windows builds compile, and `start` returns `Unsupported`.
  - Tests:
    - `c42_second_server_fails`;
    - `c42_dacl_is_current_user_only`, which reads the security descriptor back and finds exactly one allow entry, for the current user's SID. It compares SIDs and assumes no user name, because CI runs as `runneradmin`;
    - `c42_restart_after_stop`;
    - `c42_pipe_name_rules`.

- **C-43: Safe client.** T1 also adds the small crate `colmena-ipc-client` in `core/ipc-client/`.
  - It is synchronous, has no tokio, and is where all of the client's `unsafe` Win32 code lives.
  - `send_events(name, hello, events, deadline: Instant) -> Result<(), ClientError>`:
    - **Opening the pipe:** it opens the pipe with `SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION`, so the server cannot impersonate the client. When every instance is busy, it waits with `WaitNamedPipeW`, but never past the deadline.
    - **Before sending anything:** it gets the server process with `GetNamedPipeServerProcessId` and compares the user SID of that process's token with its own. If they differ, it fails with `WrongServerUser` and sends nothing.
    - **Writing:** it writes the hello and then the events, one per line, without waiting for `IpcWelcome`. Then it closes.
  - **No blocking:** each call checks the deadline. Blocking writes happen on a helper thread, so a server that never reads cannot hold the caller past the deadline.
  - **Safety comments:** every `unsafe` block has a `// SAFETY:` comment, and the crate denies `clippy::undocumented_unsafe_blocks`.
  - Tests:
    - `c43_client_rejects_other_user_server`, which uses a hook that fakes a different server SID. The hook is compiled only under `cfg(test)` or a non-default `test-hooks` feature, and is never in the shipped binary;
    - `c43_client_respects_deadline`, against a server that accepts but never reads;
    - `c43_client_sends_to_real_server`.

- **C-44: Protocol.** (Feature 008 amends this: C-156 for `mcp` connections and for `max_instances` in C-42, and C-155 adds a request and response `call` to the C-43 client.) Each connection speaks JSON Lines. The server reads with a bounded buffer: a line over 64 KiB is detected while reading, never after the whole line has been allocated, and it closes the connection.
  - **Handshake:** the first line must be an `IpcHello`, complete within 1 second, or the connection is closed.
    - A different major version gets `IpcWelcome { ok: false, reason }`, then the connection is closed.
    - An `unknown` client gets the same answer: `ok: false`, then the connection is closed.
    - Otherwise the server answers `IpcWelcome { ok: true }`. If writing the welcome fails, for example because the hook has already closed the pipe, the error is ignored and the lines already received are still processed. Pipelined lines are allowed.
  - **Events:** every later line goes through `parse_event`.
    - A `hook` client may only publish events with `source: hook`, and an `mcp` client publishes nothing directly: feature 008 (C-156) gives it one switchboard request per connection instead.
    - A valid event with the allowed source is published on the bus. Any other line is dropped, counted and logged at debug level, and the connection stays open.
  - **Limits:**
    - each complete line has a 5-second deadline, counted from the end of the previous line, so a client that trickles bytes slowly is still closed;
    - each connection may send at most 1,000 events;
    - at most 64 hook connections may be open at once, counted after their hello. A hook connection over that cap is closed right after its hello. Switchboard requests have their own cap of 16 (feature 008, C-156). When every pipe instance is in use, a client gets `ERROR_PIPE_BUSY`; it fails or waits until its own deadline.
  - Tests:
    - `c44_handshake_then_event_reaches_bus`;
    - `c44_pipelined_and_closed_before_welcome`;
    - `c44_no_hello_is_closed`;
    - `c44_wrong_major_or_unknown_client`;
    - `c44_source_mismatch_dropped`;
    - `c44_invalid_line_keeps_connection`;
    - `c44_oversized_line_closes`;
    - `c44_slow_trickle_closed`;
    - `c44_connection_cap`: with 64 open hook connections, a 65th hook connection is closed after its hello, and a new one gets in once a slot frees.

- **C-45: Load and robustness.**
  - **Load test** `c45_hook_burst`: release mode and `#[ignore]`, like C-27. 500 connections are opened over 5 seconds, each sending a hello and one event through `colmena-ipc-client`.
    - All 500 events reach a bus subscriber.
    - The p95 time from opening the connection to the bus delivering the event is under 50 ms on `windows-latest`.
  - **Bad clients** `c45_bad_clients_do_not_break_server`: none of these breaks the server, and a normal client connected right after each one still gets its event through:
    - a client that disconnects in the middle of a line;
    - a client that sends random bytes or invalid UTF-8;
    - a client that connects and never sends anything.

### `colmena-hook` binary (T2)

- **C-46: Mapping.** `adapters/claude-hooks/` is the Rust crate `colmena-claude-hooks`, which builds the binary `colmena-hook`. It depends on `colmena-contracts` and `colmena-ipc-client` only, and has no `unsafe` code of its own. Claude Code runs it with the hook JSON on stdin. The binary maps each hook event as below:

  | Hook (`hook_event_name`) | `kind` | `activity` | `tool` |
  | --- | --- | --- | --- |
  | `SessionStart` | `session_started` | `idle` | — |
  | `SessionEnd` | `session_ended` | `idle` | — |
  | `UserPromptSubmit` | `note` | `planning` | — |
  | `PreToolUse` | `tool_started` | by tool | `tool_name` |
  | `PostToolUse` | `tool_finished` | by tool | `tool_name` |
  | `PostToolUseFailure` | `error` | `failed` | `tool_name` |
  | `PermissionRequest` | `permission_requested` | `waiting_permission` | `tool_name` if present |
  | `Notification` with `notification_type` `permission_prompt` | `note` | `waiting_permission` | — |
  | other `Notification` | `note` | `idle` | — |
  | `SubagentStart` | `subagent_started` | `delegating` | — |
  | `SubagentStop` | `subagent_finished` | `idle` | — |
  | `Stop` | `note` | `idle` | — |
  | `StopFailure` | `error` | `failed` | — |
  | anything else, for example `PreCompact`, `PermissionDenied` or `PostToolBatch` | `unknown` | `idle` | — |

  - **No `permission_resolved`:** v1 never emits it. `waiting_permission` clears with the agent's next event. A permission prompt makes one `permission_requested` and at most one `note`; they are different kinds, so the UI does not show two permission requests.
  - **Activity by tool:**
    - `Edit`, `MultiEdit`, `Write` and `NotebookEdit` give `editing`;
    - `Read`, `Grep`, `Glob`, `LS`, `WebFetch` and `WebSearch` give `reading`;
    - `Task` and `Agent` give `delegating`;
    - `TodoWrite` gives `planning`;
    - every other tool, including `Bash` and `mcp__*` tools, gives `running`.
  - **Agent:**
    - `agent.id` is `claude-code:<session_id>`, `agent.kind` is `claude_code` and `agent.name` is `Claude Code`.
    - When the input has an `agent_id`, the event is a subagent's:
      - `agent.id` is `claude-code:<session_id>:<agent_id>`;
      - `agent.name` is the `agent_type`, cut to 100 characters, or `subagent` when there is none;
      - `parent_agent` is `claude-code:<session_id>`.
    - A missing or empty `session_id` becomes `unknown`.
    - Ids are cut to the contract's 200 characters, and control characters are removed from every field.
  - **Other fields:**
    - `source` is `hook`;
    - `id` is a new UUID v7, and `time` is the current time.
    - `worktree` is the hook's `cwd`, which is the current directory at hook time and not always the project root. It is omitted if it is longer than 255 characters or has control characters.
    - `branch` is read from the git `HEAD` file, without running git: if `<cwd>/.git` is a file, the binary follows its `gitdir:` line. It is omitted when HEAD is detached, not found or longer than 255 characters.
    - `tool` is cut to 255 characters.
    - `task` is the value of the `COLMENA_TASK` environment variable when `TaskId::parse` accepts it, and is omitted otherwise. Colmena sets that variable when it launches Claude Code for a task (feature 007), and the hooks inherit it.
  - **Unknown input:** missing or unknown fields never fail the mapping, and the result is always an event that `parse_event` accepts.
  - Tests:
    - `c46_maps_<hook>`, one per row, using fixture files in `adapters/claude-hooks/tests/fixtures/`;
    - `c46_tool_activity_table`;
    - `c46_subagent_ids`;
    - `c46_missing_and_oversized_fields`, covering no `session_id`, a `cwd` of 300 characters and control characters;
    - `c46_branch_from_head_file`, covering a normal checkout, a linked worktree and a detached HEAD;
    - `c46_task_from_env`, covering a valid `COLMENA_TASK`, an unset one, and one with a control character, which is omitted.

- **C-47: Privacy.** `text` is built only from the values below, then control characters are removed and the text is cut to 500 characters.
  - **File tools:** the tool name and the file path, read from `tool_input.file_path` (`Edit`, `MultiEdit`, `Write`, `Read`) or `tool_input.notebook_path` (`NotebookEdit`).
    - The path is shown relative to `cwd` only if it is lexically inside `cwd`. Both paths are normalised first: `/` and `\` are treated alike, `.` and `..` are resolved, and the comparison is case-insensitive on Windows. A UNC path or a drive letter different from `cwd`'s is outside.
    - A path outside `cwd` shows only its file name.
  - **`Bash`:**
    - From `tool_input.command`, take the first whitespace-separated token. If it contains a quote character (`"` or `'`), the text is just `Bash`. Otherwise strip its directory and a trailing `.exe`.
    - Keep it only if what remains matches `^[A-Za-z0-9._-]{1,64}$` and contains no `=`. The text is then `Bash: <program>`.
    - Otherwise the text is just `Bash`. This covers `FOO=x cmd`, quoted paths, `$(…)` and `cd x && …`.
    - Arguments are never included.
  - **`WebFetch`:** only the host of `tool_input.url`, parsed with a real URL parser, for example `WebFetch: example.com`. User info, port, path and query are dropped. An unparseable URL gives `WebFetch`.
  - **`Grep`, `Glob`, `WebSearch`, `mcp__*` and every other tool:** the tool name only.
  - **Missing input:** a missing `tool_input` key falls back to the tool name only.
  - **Fixed texts:**
    - `UserPromptSubmit` gives `Prompt submitted`, and the prompt is never sent;
    - a permission notification gives `Waiting for permission`, and any other notification gives `Notification`. The message text is never sent.
  - **Everything else:** the hook name.
  - Test `c47_no_secrets_in_text`: the serialized event never contains `SECRET123` for any of these fixtures:
    - `--token=SECRET123` as an argument;
    - `TOKEN=SECRET123 cargo build`;
    - `"C:\Program Files\SECRET123\x.exe" --k` and `"C:\SECRET123 x\x.exe"`;
    - `cd SECRET123 && ls`;
    - a prompt with `SECRET123`;
    - an edit whose content has `SECRET123`;
    - URLs `https://u:SECRET123@host:8080/p?key=SECRET123`;
    - a file path `C:\SECRET123\x.txt` outside `cwd`, and the path `cwd\..\SECRET123\x.txt`.
  - Test `c47_input_keys`: one fixture per `tool_input` key above, plus missing keys.

- **C-48: Never block, never interfere.**
  - **Exit code:** `colmena-hook` always exits with code 0.
    - The work runs in a worker thread. The main thread waits with `recv_timeout` until the budget runs out, then calls `std::process::exit(0)`.
    - A panic hook and `catch_unwind` also exit 0.
    - Argument parsing never exits with any other code: unknown arguments are ignored, and the binary does not use clap's error exit.
  - **Output:** the binary writes nothing to stdout, because Claude Code reads stdout and exit code 2 of some hooks as decisions. It writes nothing to stderr either, unless `COLMENA_HOOK_DEBUG=1` is set. The only exception is `print-settings` (C-50).
  - **Budget:** reading stdin, connecting, the handshake and the write take at most 200 ms together. When time runs out, the event is dropped.
  - **Stdin:** it is deserialized as a stream. Large fields that are not used, such as `tool_response` and `tool_input.content`, are skipped with `IgnoredAny` and never held in memory. At most 16 MiB is read.
  - Tests, each checking exit code 0 and empty stdout and stderr:
    - `c48_no_server_exits_fast`: with no pipe, the binary exits in under 300 ms;
    - `c48_bad_stdin_exits_zero`: empty stdin, invalid JSON, 20 MiB of stdin, and unknown arguments;
    - `c48_large_tool_response_still_sent`: a valid `PostToolUse` with a 2 MiB `tool_response` still produces its event;
    - `c48_slow_server_respects_budget`: a server that never reads exits within 300 ms.

- **C-49: End to end** in the adapter's `tests/` folder, with `colmena-core` as a dev-dependency.
  - The test starts an `IpcServer` on a unique `COLMENA_PIPE`.
  - It runs the built `colmena-hook` with the `PreToolUse` fixture on stdin.
  - Within 1 second, a bus subscriber receives an event with `source: hook`, `agent.kind: claude_code` and `kind: tool_started`.
  - Test `c49_hook_to_bus`.

- **C-50: `colmena-hook print-settings [--events A,B,…]`** prints the `hooks` block for `.claude/settings.json`. It ignores stdin.
  - **Shape:** `{"hooks":{"<Event>":[{"hooks":[{"type":"command","command":"<cmd>"}]}]}}`, plus `"matcher":"*"` for the tool events.
  - **Events:** by default, every named hook in the C-46 table. `--events` limits the block to the listed events, for older Claude Code versions that reject unknown events.
  - **Command:** the absolute path of the running binary, with forward slashes, in double quotes, so it works in `cmd` and in Git Bash.
  - **Docs:** the crate README states which Claude Code version the block was checked against.
  - Test `c50_print_settings_is_valid`:
    - the output parses as JSON;
    - it has the shape above and every expected event, with and without `--events`;
    - with a binary path that contains a space, the command runs through `cmd /c` and through Git Bash's `bash -c`, and exits 0 in both.
  - Writing the settings file automatically is out of scope (feature 007).

### Desktop app (T3)

- **C-51:** The app starts one `IpcServer` with its `EventBus` at start-up, keeps it in `AppState`, and stops it on exit. It uses the tokio handle that sits behind `tauri::async_runtime`, as in feature 003 T2.
  - **If start fails:** for example `AlreadyRunning`, because another Colmena is open. The app keeps working without hooks and logs the reason.
  - **Status line:** under the version line, an element with `data-testid="ipc-status"` shows either `Hooks: listening on <pipe name>` or `Hooks: unavailable (<reason>)`.
  - **New command:** `ipc_status() -> IpcStatus`, where `IpcStatus { listening: bool, pipe: Option<String>, reason: Option<String> }`. The type is local to `apps/desktop`, in Rust and in TypeScript; it is not a contract.
    - The command gets its permission file.
    - The C-08 allow-list becomes exactly `allow-app-info`, `allow-subscribe-bus`, `allow-set-demo`, `allow-ipc-status`, `core:window:default`, `core:event:default` and `core:webview:default`.
  - Test `c51_ipc_server_in_app_state` in `src-tauri`, plus the updated `c08_capabilities_minimal`.

### End-to-end (T4)

- **C-52:** Test `c52_hook_event_visible`:
  - the app starts with a unique `COLMENA_PIPE`;
  - the test runs the built `colmena-hook` with the `PreToolUse` fixture, with the same `COLMENA_PIPE`;
  - within 5 seconds, a `bus-row` whose `data-agent-id` starts with `claude-code:` is visible;
  - `ipc-status` shows `listening`.

## Out of scope

- Writing `.claude/settings.json` for the user, and launching Claude Code from Colmena: feature 007.
- Asynchronous or background command hooks, if Claude Code supports them. They can come later as a `print-settings` option.
- Unix domain sockets on macOS and Linux.
- Buffering events while Colmena is closed, which decision 0001 drops in v1.
- Answering hooks, for example approving permissions from Colmena, and `permission_resolved`.
- Storing events on disk: feature 011.
