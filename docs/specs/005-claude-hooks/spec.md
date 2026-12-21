# Feature 005: Claude Code hooks and the local IPC channel

- **Status:** Ready once features 002 (contracts) and 003 T1 (event bus) are merged.
- **Stories:** US-02
- **Decisions:** 0001 (local IPC channel) and 0003 (event format).

## Summary

The first real agent in Colmena. Claude Code runs the small `colmena-hook` binary on each hook. The binary turns the hook's JSON into a contract `Event`, then sends it through the core's named pipe. The core validates the event and publishes it on the event bus, so it appears in the UI just like the demo events.

The rules that matter most:
- a hook must never slow Claude Code down or break it;
- an event never carries file contents, prompts or full commands.

## Acceptance criteria

Criterion ids continue from feature 004. Every criterion needs a test whose name or doc comment contains its id.

### Contracts (T1)

- **C-41:** `contracts/` gains the two IPC handshake types, with generated TypeScript and JSON Schema, and the drift and orphan tests of feature 002.
  - `IpcHello { v: u32, client: IpcClient, client_version: String }`. `IpcClient` is `hook`, `mcp` or `unknown`, and `unknown` is the `#[serde(other)]` fallback. `client_version` is 1 to 64 characters, with no control characters.
  - `IpcWelcome { v: u32, ok: bool, reason: Option<String> }`. `reason` is at most 200 characters.
  - `parse_ipc_hello` follows the same version-first rule as C-17.
  - Tests:
    - `c41_hello_round_trip`;
    - `c41_hello_rejects_other_major`;
    - `c41_unknown_client_falls_back`.

### Core IPC server (T1)

- **C-42:** `colmena_core::ipc::IpcServer::start(bus: EventBus, handle: tokio::runtime::Handle, name: Option<String>) -> Result<IpcServer, IpcError>` listens on a Windows named pipe.
  - **Pipe name:** `\\.\pipe\colmena-<user>`, where `<user>` is the Windows user name:
    - lowercased;
    - every character outside `[a-z0-9-]` becomes `-`;
    - cut to 32 characters.
    - The `COLMENA_PIPE` environment variable overrides the whole name, and so does the `name` argument. Tests use both.
  - **Pipe security:**
    - the pipe is created with `FILE_FLAG_FIRST_PIPE_INSTANCE`, so starting a second server on the same name returns `AlreadyRunning`;
    - it is created with `PIPE_REJECT_REMOTE_CLIENTS`;
    - its DACL grants access only to the current user's SID.
  - **Stopping:** `IpcServer::stop()`, or dropping the server, closes the pipe. After that, a new server can start on the same name.
  - **Other systems:** non-Windows builds compile, and `start` returns `Unsupported`. The Unix socket comes later.
  - Tests:
    - `c42_second_server_fails`;
    - `c42_dacl_is_current_user_only`, which reads the pipe's security descriptor back and finds exactly one allow entry, for the current user's SID;
    - `c42_restart_after_stop`.

- **C-43:** Protocol. Each connection speaks JSON Lines.
  - **Handshake:** the first line must be an `IpcHello`, within 1 second. Otherwise the server closes the connection.
    - If the major version differs, the server answers `IpcWelcome { ok: false, reason }` and closes.
    - Otherwise it answers `IpcWelcome { ok: true }`.
  - **Events:** each later line goes through `parse_event`.
    - A valid event whose `source` matches the client is published on the bus. A `hook` client may only send `source: hook`; any other source is dropped.
    - Invalid lines are dropped, counted and logged at debug level, and the connection stays open.
  - **Limits:**
    - a line over 64 KiB closes the connection;
    - at most 1,000 events per connection;
    - at most 64 open connections, and the 65th is refused at once;
    - a connection with no line for 5 seconds is closed.
  - Tests:
    - `c43_handshake_then_event_reaches_bus`;
    - `c43_no_hello_is_closed`;
    - `c43_wrong_major_gets_welcome_false`;
    - `c43_source_mismatch_dropped`;
    - `c43_invalid_line_keeps_connection`;
    - `c43_oversized_line_closes`;
    - `c43_connection_cap`.

- **C-44:** Load test, release mode, `#[ignore]` like C-27. 500 connections are opened over 5 seconds, 100 per second. Each sends a hello and one event, then closes.
  - All 500 events reach a bus subscriber.
  - The p95 time from opening the connection to the bus delivering the event is under 50 ms on `windows-latest`.
  - Test `c44_hook_burst`.

- **C-45:** Robustness. None of these breaks the server, and a normal client connected right after each one still gets its event through:
  - a client that disconnects in the middle of a line;
  - a client that sends random bytes or invalid UTF-8;
  - a client that connects and then never sends anything.
  - Test `c45_bad_clients_do_not_break_server`.

### `colmena-hook` binary (T2)

- **C-46:** `adapters/claude-hooks/` is the Rust crate `colmena-claude-hooks`, which builds the binary `colmena-hook`. Claude Code runs it as `colmena-hook` with the hook JSON on stdin. The binary maps each hook event as below:

  | Hook (`hook_event_name`) | `kind` | `activity` | `tool` |
  | --- | --- | --- | --- |
  | `SessionStart` | `session_started` | `idle` | — |
  | `SessionEnd` | `session_ended` | `idle` | — |
  | `UserPromptSubmit` | `note` | `planning` | — |
  | `PreToolUse` | `tool_started` | by tool, see below | `tool_name` |
  | `PostToolUse` | `tool_finished` | by tool | `tool_name` |
  | `PostToolUseFailure` | `error` | `failed` | `tool_name` |
  | `PermissionRequest`, or `Notification` with `notification_type` `permission_prompt` | `permission_requested` | `waiting_permission` | `tool_name` if present |
  | other `Notification` | `note` | `idle` | — |
  | `SubagentStart` | `subagent_started` | `delegating` | — |
  | `SubagentStop` | `subagent_finished` | `idle` | — |
  | `Stop` | `note` | `idle` | — |
  | anything else | `unknown` | `idle` | — |

  - **Activity by tool:**
    - `Edit`, `MultiEdit`, `Write` and `NotebookEdit` give `editing`;
    - `Read`, `Grep`, `Glob`, `LS`, `WebFetch` and `WebSearch` give `reading`;
    - `Task` and `Agent` give `delegating`;
    - `TodoWrite` gives `planning`;
    - every other tool, including `Bash` and `mcp__*` tools, gives `running`.
  - **Agent:**
    - `agent.id` is `claude-code:<session_id>`, `agent.kind` is `claude_code` and `agent.name` is `Claude Code`.
    - When the hook input has an `agent_id`, for a subagent, `agent.id` becomes `claude-code:<session_id>:<agent_id>`. `agent.name` becomes the `agent_type`, or `subagent` when there is none. `parent_agent` is `claude-code:<session_id>`.
    - Ids longer than the contract's 200 characters are cut.
  - **Other fields:**
    - `source` is `hook`;
    - `id` is a new UUID v7, and `time` is the current time;
    - `worktree` is the hook's `cwd`.
    - `branch` is read from the git `HEAD` file. If `<cwd>/.git` is a file, the binary follows its `gitdir:` line. Git is never run. `branch` is omitted when HEAD is detached or not found.
  - **Unknown input:** missing or unknown fields never fail the mapping, and the result is always an event that `parse_event` accepts.
  - Tests:
    - `c46_maps_<hook>`, one per row, using fixture files in `adapters/claude-hooks/tests/fixtures/`;
    - `c46_tool_activity_table`;
    - `c46_subagent_ids`;
    - `c46_branch_from_head_file`, which covers a normal checkout, a linked worktree and a detached HEAD.

- **C-47:** Privacy. `text` is a short summary, built only from these values:
  - **File tools** (the editing and reading tools above, except the web ones): the tool name and the file path. The path is relative to `cwd` when it is inside it; otherwise it is only the file name.
  - **`Bash`:** `Bash: ` plus only the file name of the first program in the command, for example `Bash: cargo`. The arguments are never included.
  - **`WebFetch`:** the host of the URL only.
  - **`Grep`, `Glob`, `WebSearch`, `mcp__*` and other tools:** the tool name only.
  - **`UserPromptSubmit`:** the fixed text `Prompt submitted`. The prompt is never sent.
  - **Notifications:** the fixed text `Waiting for permission` or `Notification`. The message text is never sent.
  - **Everything else:** the hook name.
  - Control characters are removed, and the text is cut to 500 characters.
  - Test `c47_no_secrets_in_text`: the fixtures contain a Bash command with `--token=SECRET123`, a prompt with `SECRET123`, a file edit whose content has `SECRET123`, and a URL with `?key=SECRET123`. The serialized event never contains `SECRET123`.

- **C-48:** Never block, never interfere.
  - **Always succeed:** `colmena-hook` always exits with code 0, and always prints nothing to stdout. Claude Code reads stdout and the exit code of some hooks as decisions, so the hook must never send either.
  - **Stderr:** it writes nothing to stderr either, unless `COLMENA_HOOK_DEBUG=1` is set.
  - **Time budget:** reading stdin, connecting, the handshake and the write take at most 200 ms together. When time runs out, the event is dropped. The binary never waits for `IpcWelcome` longer than this budget.
  - **Stdin:** at most 1 MiB of stdin is read; the rest is ignored.
  - Tests, each checking exit code 0 and empty stdout:
    - `c48_no_server_exits_fast`: with no pipe, the binary exits in under 300 ms;
    - `c48_bad_stdin_exits_zero`: empty stdin, invalid JSON and 2 MiB of stdin;
    - `c48_slow_server_respects_budget`: a fake pipe server that never answers.

- **C-49:** End to end, in the adapter's `tests/`, with `colmena-core` as a dev-dependency.
  - The test starts an `IpcServer` on a unique `COLMENA_PIPE`.
  - It runs the built `colmena-hook` binary with the `PreToolUse` fixture on stdin.
  - Within 1 second, a bus subscriber receives an event with `source: hook`, `agent.kind: claude_code` and `kind: tool_started`.
  - Test `c49_hook_to_bus`.

- **C-50:** `colmena-hook print-settings` prints the `hooks` block that a user pastes into `.claude/settings.json`.
  - The block covers every hook in the C-46 table.
  - Every command is the absolute path of the running binary, quoted so that paths with spaces work.
  - Test `c50_print_settings_is_valid`: the output parses as JSON, covers every hook in C-46, and each command names the binary.
  - Writing the settings file automatically is out of scope (feature 007).

### Desktop app (T3)

- **C-51:** The app starts one `IpcServer` with its `EventBus` at start-up, keeps it in `AppState`, and stops it on exit.
  - **If start fails:** for example with `AlreadyRunning` because a second Colmena is open, the app keeps working without hooks and logs the reason.
  - **Status line:** an element with `data-testid="ipc-status"` sits under the version line. It shows `Hooks: listening on <pipe name>` or `Hooks: unavailable (<reason>)`.
  - **New command:** this needs a new Tauri command, `ipc_status() -> IpcStatus`. It gets its permission file and an entry in the C-08 allow-list, as in feature 003 C-29.
  - Test `c51_ipc_server_in_app_state`, in `src-tauri`.

### End-to-end (T4)

- **C-52:** Test `c52_hook_event_visible`:
  - the app starts with a unique `COLMENA_PIPE`;
  - the test runs the built `colmena-hook` with the `PreToolUse` fixture, with `COLMENA_PIPE` set to the same name;
  - within 5 seconds, a `bus-row` whose `data-agent-id` starts with `claude-code:` is visible;
  - `ipc-status` shows `listening`.

## Out of scope

- Writing `.claude/settings.json` for the user, and launching Claude Code from Colmena: feature 007.
- Unix domain sockets on macOS and Linux.
- Buffering events while Colmena is closed (decision 0001: dropped in v1).
- Answering hooks, for example approving permissions from Colmena: a later feature.
- Storing events on disk: feature 011.
