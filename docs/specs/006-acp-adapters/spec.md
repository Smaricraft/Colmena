# Feature 006: ACP adapters for Grok Build and OpenCode

- **Status:**
  - T1 to T3 are ready once feature 002 (contracts) is merged.
  - T4 also needs feature 003 T2, which adds `subscribe_bus` and the `bus-row` UI.
- **Stories:** US-02, plus the first step of US-04: send a prompt and read the reply.
- **Decisions:** 0003 (event format). `plan.md` explains why the adapter runs inside the app, and sketches the API.
- **Protocol:** [Agent Client Protocol](https://agentclientprotocol.com) version 1, over stdio.

## Summary

Colmena becomes an ACP **client**. It starts an agent such as Grok Build or OpenCode as a child process in a folder the user chooses, and talks to it over stdio with JSON-RPC.

Three kinds of thing come back from the agent, and each goes somewhere different:
- **what the agent does** becomes contract `Event`s with `source: acp`, published on the event bus like the hook events of feature 005;
- **the reply text** goes to the UI over a local channel, and is never stored in an event;
- **permission requests** go to the user, who allows or rejects each one.

The rules that matter most:
- the agent is an untrusted program. Everything it writes is parsed defensively and within limits, and a broken or hostile agent can never crash or freeze Colmena;
- an event never carries file contents, prompts, reply text, tool titles, commands or URLs. It holds only fixed texts, enum values, numbers and paths computed by Colmena. The one exception is the `tool` field, which may hold the agent's own tool name after a strict format check (C-71);
- Colmena never answers yes to a permission request on its own;
- in v1, Colmena gives the agent no file system or terminal access through the protocol. The agent uses its own tools.

## Trust model

- **The agent process.** Its output is untrusted. It runs as the same Windows user, so it can already do anything that user can. Colmena does not sandbox it; containers come in v2. Colmena only makes sure that the agent's output cannot harm the app, and that the events stay private.
- **Permission titles.** The agent writes them, and they can lie, for example about what a command does. So the permission dialog also shows the tool kind and the C-72 path, which Colmena computes itself, and it marks the title as the agent's own words.
- **The webview.**
  - It names a launch profile by id and never sends a program or its arguments, so it cannot start an arbitrary program.
  - It does choose the folder, the prompts and the permission answers. A compromised webview could therefore drive an agent in any repository and approve the agent's requests.
  - The defence against that is the webview's own lockdown: the C-08 CSP and the minimal capability list. A native folder dialog would add nothing, because it hands the path back to the same webview.
  - The folder is checked as untrusted input (C-73).

## Acceptance criteria

Criterion ids continue from feature 011. Every criterion needs a test whose name or doc comment contains its id.

### Protocol client (T1)

- **C-67: Crate and wire types.** `adapters/acp/` is the Rust library crate `colmena-acp`. It depends on `colmena-contracts`, has no `unsafe` code, and does not depend on `colmena-core`. It declares the features `fake-agent` and `fake-profile`, which stay empty until T3 fills them in.
  - **Framing:** JSON-RPC 2.0, one message per line, in UTF-8, ended by `\n`.
    - A trailing `\r` is stripped and blank lines are skipped.
    - A last line with no `\n` at end of file is dropped and counted as a bad line.
    - Outgoing lines are written by `serde_json`, so they never contain a newline.
  - **Types:** serde types for the subset of ACP v1 used in this spec.
    - Unknown fields are ignored.
    - An unknown enum value becomes an `Unknown` variant (for a tool kind, `other`), and the rest of the message is still read.
  - **Ids:** an id from the agent may be a number or a string. It is kept exactly as received and echoed back unchanged in the reply.
  - Tests:
    - `c67_round_trip_messages`, with fixture lines from the ACP docs for every request, response and notification this spec uses;
    - `c67_unknown_fields_and_variants`;
    - `c67_crlf_blank_and_unterminated_lines`;
    - `c67_string_and_number_ids`.

- **C-68: Handshake and session.** `AcpClient::connect(reader, writer, options)` works over any `AsyncRead` and `AsyncWrite`, so tests need no process. It runs `initialize` and then `session/new`, and returns once the session exists. The API is sketched in `plan.md`.
  - **`initialize`:**
    - It sends `protocolVersion: 1`, `clientInfo { name: "colmena", version }`, and `clientCapabilities` with `fs.readTextFile: false`, `fs.writeTextFile: false` and `terminal: false`.
    - A reply with a `protocolVersion` other than 1 fails with `UnsupportedVersion { agent }`.
    - Without a reply within `options.init_timeout`, the default being 60 seconds, it fails with `Timeout`. Cold starts through a Node `.cmd` shim can be slow.
  - **`session/new`:** sends the session folder as `cwd` and `mcpServers: []`. Feature 008 adds Colmena's MCP server here (C-165).
    - An error `-32000` fails with `AuthRequired`. Colmena does not call `authenticate` in v1.
    - Without a reply within 60 seconds, it fails with `Timeout`.
    - The returned `sessionId` is kept to check later messages, but is never used in event ids (C-71).
  - **`session/prompt`:** sends one `text` content block.
    - Only one turn may run at a time per session. A second call fails with `Busy`.
    - There is no timeout, because turns can be long. A silent agent can always be cancelled.
    - The turn ends with the agent's `stopReason`: `end_turn`, `max_tokens`, `max_turn_requests`, `refusal` or `cancelled`. Any other value becomes `Unknown`.
  - **Cancelling:**
    - `cancel()` sends the `session/cancel` notification, and answers every pending permission request with `{"outcome":{"outcome":"cancelled"}}`.
    - If the prompt reply has not arrived 10 seconds later, the session is closed with `CancelTimeout`.
    - With no turn running, `cancel()` does nothing and returns `Ok`.
  - **Session check:** a `session/update` with a different `sessionId` is ignored and counted. A `session/request_permission` with a different `sessionId` is answered with error `-32602`.
  - **Request ids:** Colmena's own request ids are increasing integers. A response with an unknown id is ignored and counted. It does not count as a bad line.
  - Tests:
    - `c68_initialize_and_new_session`, which checks the exact capabilities sent;
    - `c68_rejects_other_version`;
    - `c68_auth_required`;
    - `c68_handshake_timeouts`, with tokio's paused clock;
    - `c68_prompt_stop_reasons`, including an unknown one;
    - `c68_second_prompt_is_busy`;
    - `c68_cancel_answers_pending_permissions`, which checks the exact JSON sent;
    - `c68_cancel_while_silent` and `c68_cancel_timeout_closes`;
    - `c68_cancel_without_turn`;
    - `c68_other_session_id`.

- **C-69: Requests from the agent.**
  - **`session/request_permission`:** the request reaches the session owner as a `PermissionRequest` with:
    - a local `request` id, which is a UUID v7;
    - the `toolCallId`;
    - the tool kind;
    - the title, which stays local (C-72);
    - the options, each with `optionId`, `name` and `kind`.

    A request with no options, more than 16 options, or fields that do not parse is answered with error `-32602` and never reaches the owner. An option `kind` that is a string but not a known value becomes `Unknown`, as in C-67. Such an option is shown and can be chosen by the user, but is never picked automatically.
  - **Answering:** the owner calls `answer_permission(request, option_id)`.
    - The `option_id` must be one of that request's options, or the call fails with `UnknownOption`.
    - The reply is `{"outcome":{"outcome":"selected","optionId":…}}`.
    - An unknown or already answered `request` fails with `UnknownRequest`.
  - **No answer in time:** after 5 minutes, the client picks the first option whose kind is `reject_once`.
    - If there is none, it cancels the turn as in C-68, because in ACP `cancelled` means the turn was cancelled.
    - It never picks an `allow_*` option on its own, and never `reject_always`, which lasts beyond the session.
  - **Too many at once:** at most 16 permission requests may be pending per session. A 17th gets the same automatic answer as a timeout, straight away.
  - **Every other request** is answered with error `-32601`. That includes `fs/read_text_file`, `fs/write_text_file` and `terminal/*`, which Colmena does not advertise. Unknown notifications are ignored.
  - Tests:
    - `c69_permission_round_trip`;
    - `c69_unknown_option_rejected`;
    - `c69_timeout_picks_reject_once`;
    - `c69_never_auto_allows`: with only `allow_once` and `allow_always` options, a timeout cancels the turn;
    - `c69_pending_cap`;
    - `c69_malformed_permission_requests`, covering empty options, 17 options and a `kind` that is not a string;
    - `c69_unknown_option_kind`;
    - `c69_fs_and_terminal_get_method_not_found`, with both a string id and a number id.

- **C-70: Limits and bad agents.** None of these crashes, panics or blocks the client. Each one either ends the session with a clear `AcpError`, or is ignored and counted.
  - **Long lines:** a line over 4 MiB is detected while it is being read, before it is fully allocated. It closes the session with `LineTooLong`.
  - **Bad lines:** a line that is not valid JSON-RPC is ignored and counted. That includes invalid JSON, invalid UTF-8, a batch array, and a response with no `id`. After 100 bad lines in one session, the session closes with `TooManyBadLines`.
  - **Agent exit:** if the agent closes stdout or exits during a request, that request fails with `AgentExited` and does not hang.
  - **Writes:** each write to the agent has a 5-second deadline, so an agent that stops reading cannot block Colmena. When the deadline passes, the session closes with `WriteTimeout`.
  - **Order:** the notifications of one session reach the owner in the order they were read.
  - Tests:
    - `c70_line_too_long`;
    - `c70_bad_lines`;
    - `c70_agent_exits_mid_request`;
    - `c70_agent_stops_reading`;
    - `c70_notifications_in_order`.

### Mapping and privacy (T2)

- **C-71: Mapping to events.** `SessionMapper` turns what the client sees into contract events. Every event it makes is accepted by `parse_event`.
  - **Fields of every event:**
    - `source: acp`, a new UUID v7 `id`, and the current `time`;
    - `agent.id` is `<profile>:<session>`, where `<session>` is a UUID v7 that Colmena makes when the session starts. The agent's own `sessionId` is never used;
    - `agent.kind` and `agent.name` come from the profile (C-73);
    - `worktree` is the canonical session folder, omitted when it is longer than 255 characters;
    - `branch` is read from the folder's git `HEAD` file, with the rules of C-46;
    - `task` is the session's task id when one was given to `AcpSession::start`, and is omitted otherwise (feature 007).

  | What happens | `kind` | `activity` | `tool` |
  | --- | --- | --- | --- |
  | session created | `session_started` | `idle` | — |
  | `agent_message_chunk` that starts a new message | `note` | `planning` | — |
  | `agent_thought_chunk` that starts a new thought | `note` | `planning` | — |
  | a `toolCallId` seen for the first time, in a `tool_call` or a `tool_call_update` | `tool_started` | by tool kind | by tool |
  | `status: completed` for a tool call, once per `toolCallId` | `tool_finished` | by tool kind | by tool |
  | `status: failed` for a tool call, once per `toolCallId` | `error` | `failed` | by tool |
  | `plan` | `note` | `planning` | — |
  | `current_mode_update` | `note` | `idle` | — |
  | `session/request_permission` that reaches the owner | `permission_requested` | `waiting_permission` | by tool |
  | permission answered, by the user, a timeout, the cap or a cancel | `permission_resolved` | `idle` | by tool |
  | prompt reply with a `stopReason` | `note` | `idle` | — |
  | a session-fatal error, or an `Rpc` error reply to a prompt, after the session was created | `error` | `failed` | — |
  | session closed, or agent process exited | `session_ended` | `idle` | — |

  - **Rules for tool calls:**
    - A first sight that already has `status: completed` or `failed` gives `tool_started` and then the final event.
    - For each `toolCallId`, the mapper remembers the latest non-empty `kind`, the first `locations` entry and the optional ACP `name`. An update without them uses the remembered values, and a missing kind is `other`.
    - At most 10,000 tool ids are remembered per session; past that, the oldest are forgotten. A forgotten id that comes back counts as a first sight again.
  - **Starting a new message:** a chunk starts a new message when its `messageId` differs from the previous chunk's. With no `messageId`, it starts a new message when the previous mapped update of the session was not a chunk of the same type. Updates in the "No events" list below do not count as the previous update.
  - **No events for:** `user_message_chunk`, `available_commands_update`, `usage_update`, `session_info_update`, `config_option_update` or unknown updates. They are counted.
  - **Activity by tool kind:**
    - `read`, `search` and `fetch` give `reading`;
    - `edit`, `delete` and `move` give `editing`;
    - `execute` gives `running`;
    - `think` and `switch_mode` give `planning`;
    - `other` gives `running`.
  - **`tool`:** the ACP `name` when it is present and matches `^[A-Za-z0-9._:-]{1,64}$`. Otherwise it is the tool kind, for example `edit`. `name` is optional in ACP, and many agents leave it out.
  - **Which errors become events:** only the errors in C-72's error table, plus any other error that closes a created session. Errors returned to the caller of a single call, such as `Busy`, `UnknownOption` and `UnknownRequest`, never become events.
  - **Start and end:**
    - A start that fails before the session exists, for example with `AuthRequired`, emits no events. The error goes back to the caller.
    - `session_ended` is emitted exactly once per created session. If the agent exits with a non-zero code or is killed, an `error` event comes just before it.
  - **Rate limit:** each session may publish at most 200 events in a burst and 50 per second after that.
    - Events over the limit are dropped and counted.
    - When dropping ends, one `note` is emitted with the text `Events dropped (<n>)`.
    - `session_ended`, `permission_requested` and `permission_resolved` are never dropped.
  - Tests:
    - `c71_maps_<row>`, one per table row, with fixture lines in `adapters/acp/tests/fixtures/`;
    - `c71_message_coalescing`, including chunks with no `messageId` and ignored updates between them;
    - `c71_tool_kind_activity`;
    - `c71_tool_name_rule`;
    - `c71_tool_call_state`, covering a first sight already finished, an update for an unseen id, and remembered kind and location;
    - `c71_ids_ignore_agent_session_id`;
    - `c71_task_on_every_event`;
    - `c71_session_ended_once`;
    - `c71_rate_limit`.

- **C-72: Privacy.** Event `text` is built only from the values below. Unicode format characters (category Cf, which includes bidi controls such as U+202E) and control characters are then removed, and the text is cut to 500 characters. Only Colmena's fixed texts, enum values, integers and C-72 paths are ever interpolated into `text`. The `tool` field is the one place an agent-supplied value can appear: the ACP `name`, and only when it passes C-71's format check. `c72_no_secrets_in_events` therefore does not put `SECRET123` in `name`.
  - **Tool events:** these are `tool_started`, `tool_finished`, `error` for a tool, `permission_requested` and `permission_resolved`. For them:
    - for kinds `read`, `edit`, `delete` and `move`, the text is the kind and the path of the remembered location, for example `edit: src/main.rs`.
      - The path follows C-47: it is relative to the session folder when it is lexically inside it, and only the file name otherwise.
      - Format characters are removed from paths too.
    - For every other kind, or when there is no location, the text is the kind alone.
    - `error` for a tool adds ` failed`, for example `edit: src/main.rs failed`.
    - `permission_resolved` adds the outcome: ` allowed`, ` rejected` or ` cancelled`. The outcome comes from the chosen option's kind, never from its name: `allow_*` gives `allowed`, `reject_*` and `Unknown` give `rejected`, and a cancelled turn gives `cancelled`.
  - **Fixed texts:**

    | Event | `text` |
    | --- | --- |
    | session started | `Session started` |
    | message | `Agent message` |
    | thought | `Thinking` |
    | `plan` | `Plan updated (<n> entries)` |
    | `current_mode_update` | `Mode changed` |
    | prompt reply | `Turn ended: <stop reason>`, where the stop reason is one of the five ACP values or `unknown` |
    | dropped events | `Events dropped (<n>)` |
    | session ended | `Session ended` |

  - **Errors not tied to a tool:**

    | `AcpError` | `text` |
    | --- | --- |
    | `Rpc { code }` on a prompt | `Prompt failed (code <code>)` |
    | `LineTooLong` | `Agent line too long` |
    | `TooManyBadLines` | `Too many invalid lines from agent` |
    | `WriteTimeout` | `Agent stopped reading` |
    | `CancelTimeout` | `Agent did not stop after cancel` |
    | `AgentExited { code }` | `Agent exited (code <code>)`, or `Agent was killed` when there is no code |
    | any other error that closes the session, such as `Timeout` or `Io` | `Session error` |

  - **Never in an event:**
    - a tool's `title`, `rawInput`, `rawOutput` or `content`, including diffs;
    - message, thought or plan text, mode ids, or an unknown `stopReason` string;
    - the prompt;
    - permission option names;
    - the agent's stderr;
    - the `message` or `data` of JSON-RPC errors.
  - **Local output:** what the agent says reaches the UI as `AcpOutput`, separately from events. `AcpOutput` is never published on the bus, and never stored. It is one of:
    - `AgentText { message, text }`, from the `text` blocks of `agent_message_chunk`. Other block types give `[image]`, `[audio]` or `[resource]`;
    - `Permission(PermissionRequest)`;
    - `PermissionClosed { request }`;
    - `TurnEnded { stop_reason }`;
    - `Ended { reason }`.
  - **Rules for local text:**
    - **Escape sequences are removed:**
      - CSI (`ESC [` up to a final byte from `0x40` to `0x7E`);
      - OSC (`ESC ]` up to BEL or `ESC \`);
      - DCS (`ESC P` up to `ESC \`);
      - any other `ESC` with the character after it;
      - C1 controls;
      - a stray or truncated escape at the end of the text.
    - Control characters other than `\n` and `\t` are removed.
    - Format characters are removed from permission titles, option names and paths.
    - A permission title is cut to 200 characters, and an option name to 100.
    - At most 4 MiB of `AgentText` is forwarded per turn. After that, one `[output truncated]` item is sent, and the rest of the turn's text is dropped.
  - Test `c72_no_secrets_in_events`: no serialized event contains `SECRET123` when it appears in any of these:
    - a tool's `title`, `rawInput`, `rawOutput`, a `content` text block or a diff;
    - a message chunk, a thought chunk, a plan entry or a mode id;
    - an unknown `stopReason`;
    - the prompt;
    - a permission option name;
    - stderr;
    - the `message` or `data` of an error;
    - a location outside the folder (`C:\SECRET123\x.txt`), and `<folder>\..\SECRET123\x.txt`.
  - Test `c72_local_output_rules`: CSI, OSC, DCS and truncated escapes, C1 controls, bidi characters, non-text blocks, the title and option cuts, and the 4 MiB cap.

### Processes and fake agent (T3)

- **C-73: Launch profiles and processes.** `AcpSession::start(profile, folder, task: Option<TaskId>, sink)` starts the agent and runs `AcpClient::connect`. v1 targets Windows; other systems compile and run with the limits noted below.
  - **Profiles** are fixed in code. The webview names a profile by id, and never sends a program or its arguments:

    | Profile id | Program | Arguments | `agent.kind` | `agent.name` |
    | --- | --- | --- | --- | --- |
    | `grok-build` | `grok` | `agent stdio` | `grok_build` | `Grok Build` |
    | `opencode` | `opencode` | `acp` | `opencode` | `OpenCode` |
    | `fake` | value of `COLMENA_ACP_FAKE_AGENT` | none | `other` | `Fake ACP agent` |

    The `fake` profile exists only in builds with the crate's non-default feature `fake-profile`, and only when the process started with `COLMENA_ACP_FAKE_AGENT` set to the absolute path of an existing file. The variable is read once, at start-up. Release builds without the feature never offer it.
  - **Finding the program:** it is looked up on `PATH`, plus `PATHEXT` on Windows, with `which::which_in`.
    - The search path is the absolute entries of `PATH` only. Relative entries, the current directory and the session folder are never searched.
    - The process is started from the absolute path the lookup returns, never from the bare program name.
    - If the program is not found, the error is `AgentNotInstalled { program }`.
    - npm installs often resolve to a `.cmd` file. That is allowed because the arguments are constants. The pinned toolchain (1.100.1) includes the Rust fix that escapes or refuses unsafe batch arguments.
  - **Folder:** it must be an absolute path to an existing directory, or the error is `BadFolder`.
    - It is canonicalised once with `dunce::canonicalize`, which resolves `..`, short names and links without adding a `\\?\` prefix to local paths.
    - The canonical folder must be the root of a git work tree or of a linked worktree, which means it has a `.git` file or folder. A subfolder of a repository is rejected with the message `Choose the root of a repository or worktree`.
    - That one canonical path is used everywhere: as the process's working directory, the ACP `cwd`, the event `worktree` and the base for C-72 paths.
  - **Process:**
    - stdin, stdout and stderr are piped.
    - On Windows, the process is created with `CREATE_NO_WINDOW`, so no console window flashes.
    - The environment is inherited unchanged.
    - stderr is read continuously, so the agent never blocks on a full pipe. Only the last 8 KiB is kept, and only in memory. With `COLMENA_ACP_DEBUG=1` it is added to the app's debug log on standard error when the session ends. It is never written to a file.
  - **Stopping:** `stop()` cancels a running turn as in C-68, closes stdin, and waits up to 3 seconds for the process to exit.
    - If the process has not exited by then, and while the `Child` handle is still held and `try_wait()` shows it has not exited, the whole process tree is killed.
    - On Windows, the kill uses `%SystemRoot%\System32\taskkill.exe /PID <pid> /T /F`, by absolute path and never found on `PATH`. This also ends the `node` process behind a `.cmd`.
    - On other systems, only the direct child is killed in v1.
    - Dropping an `AcpSession` does the same, without the wait.
  - **Limit:** an `AcpManager` holds at most 8 sessions at once. `AcpManager::start(profile_id, folder, task: Option<TaskId>, sink)` starts one. A ninth start fails with `TooManySessions`.
  - Tests, using the fake agent of C-74:
    - `c73_profiles_are_fixed`;
    - `c73_fake_profile_needs_feature_and_env`;
    - `c73_not_installed`;
    - `c73_bad_folder`, covering a relative path, a missing path, a file, a folder outside any repository and a subfolder of a repository;
    - `c73_ignores_program_in_folder`: a `grok.cmd` in the session folder, or in a relative `PATH` entry, is never run;
    - `c73_stop_kills_process_tree`, where the fake agent starts a child that sleeps, and after `stop()` neither process is alive;
    - `c73_stderr_flood_does_not_block`;
    - `c73_session_cap`.
  - **Shared helpers:** the crate exposes `colmena_acp::process::resolve_program(name, search_path: Option<&OsStr>) -> Result<PathBuf, AcpError>`, where `search_path` replaces `PATH` for tests, and `colmena_acp::process::kill_tree(&mut Child)`, which carry the lookup and stop rules above. Feature 007's Claude Code launcher reuses them, so the rules live in one place.

- **C-74: Fake agent and end to end.**
  - **Binary:** the crate has a binary `colmena-acp-fake`, which needs the non-default feature `fake-agent` (`required-features`), so it is never built for releases.
    - The process tests of C-73 and C-74 live in `adapters/acp/tests/process.rs`. They are declared as a `[[test]]` with `required-features = ["fake-agent", "fake-profile"]`, and find the binary through `env!("CARGO_BIN_EXE_colmena-acp-fake")`.
    - A plain `cargo test --workspace` skips them. CI runs them with `cargo test -p colmena-acp --features fake-agent,fake-profile`; see `plan.md`.
    - Tests that need a session folder create a temporary folder and run `git init` in it.
  - **Scenarios:** it plays the scenario named in `COLMENA_ACP_FAKE_SCENARIO`. The default is `basic`:
    - `basic`, in this order:
      1. a message chunk with `hello from fake`;
      2. a `tool_call` of kind `edit`, with a location inside `cwd`;
      3. a permission request with the options `allow_once` and `reject_once`;
      4. a `tool_call_update` that is `completed` if the answer was allow, and `failed` otherwise;
      5. `end_turn`.
    - `secrets`: puts `SECRET123` in every field that C-72 lists.
    - `grandchild`, `stderr_flood`, `silent`, `flood`, `crash`, `bad_version` and `auth_required`, for the tests above.
  - **Real recordings:** T3 also records, with each agent installed on the worker's machine (`grok` and `opencode`), one real `initialize`, `session/new` and short prompt.
    - The lines are saved as extra fixtures in `adapters/acp/tests/fixtures/recorded/`, with any private text replaced.
    - The PR notes the agent versions, and lists any agent that is not installed as not recorded.
    - Test `c74_recorded_fixtures_parse` runs every recorded line through the T1 types and the T2 mapper, with no error and no panic.
  - **End to end:** test `c74_fake_agent_to_events` starts the fake agent through `AcpSession` with a collecting sink, sends a prompt, and answers the permission with `reject_once`. It checks that:
    - the event kinds arrive in this order: `session_started`, `note`, `tool_started`, `permission_requested`, `permission_resolved`, `error`, `note`;
    - the `AgentText` output contains `hello from fake`;
    - after `stop()`, exactly one `session_ended` arrives.

### Desktop app (T4)

- **C-75: Commands.** The app holds an `AcpManager` in `AppState`. On exit, it stops every session.
  - **The sink:**
    - It publishes events on the `EventBus` and sends `AcpOutput` to the session's Tauri `Channel`.
    - Both calls return at once and never block the session's reader.
    - If the channel cannot take an `AgentText`, that text is dropped and the turn is marked truncated. `Permission` and `Ended` items are always delivered.
  - **Commands:**
    - `acp_profiles() -> Vec<AcpProfileInfo>`, with `AcpProfileInfo { id, name, installed: bool }`;
    - `acp_start(profile: String, folder: String, on_output: Channel<AcpOutput>) -> Result<String, String>`, which returns the session id;
    - `acp_prompt(session: String, text: String)`. The text is 1 to 16,000 characters. The command returns as soon as the prompt is sent, and the reply comes through the channel;
    - `acp_cancel(session)`;
    - `acp_stop(session)`;
    - `acp_answer_permission(session, request, option_id)`.
  - **Types:** `AcpProfileInfo` and the TypeScript mirror of `AcpOutput` are local to `apps/desktop`. They are not contracts.
  - **Fake profile:** the desktop crate gets a non-default feature `e2e-fake-acp`, which turns on `colmena-acp/fake-profile`. Only the e2e build uses it.
  - **Permissions:** each command gets its own permission file. The C-08 allow-list grows by exactly `allow-acp-profiles`, `allow-acp-start`, `allow-acp-prompt`, `allow-acp-cancel`, `allow-acp-stop` and `allow-acp-answer-permission`.
  - **Errors** reach the webview as short strings, for example `Agent not installed: grok`. They never include stderr.
  - Tests in `src-tauri`:
    - `c75_manager_in_app_state`;
    - `c75_prompt_length_limits`;
    - `c75_unknown_session`;
    - the updated `c08_capabilities_minimal`.

- **C-76: Agent panel (minimal).** The shell gets a small panel, `data-testid="acp-panel"`. The full agent panel is feature 009.
  - **Note:** feature 014 (C-151) moves the chat into the Agent panel, keeps this permission dialog but opens it from feature 009's banner, and removes this minimal panel.
  - **Starting a session:**
    - a profile picker, where profiles that are not installed are disabled and marked `not installed`;
    - a folder field and a `Start` button.
  - **During a session:** a prompt box with `Send`, plus `Cancel` and `Stop`.
  - **Output:** the reply text appears in `data-testid="acp-output"`.
    - It is rendered as plain text, never as HTML or Markdown.
    - The end of each turn is shown as a line.
  - **Permission requests:** each one opens `data-testid="acp-permission"`.
    - The dialog shows the tool kind and the C-72 path prominently, and the title marked as the agent's own words.
    - It has one button per option, labelled with the option's name and kind.
    - Closing the dialog without choosing does not answer the request, so the C-69 timeout still applies.
  - **Ended sessions:** when `Ended` arrives, the panel shows the reason and enables `Start` again. For `AuthRequired`, the reason is `Run <program> once in a terminal to log in`.
  - Test: a component test `c76_panel_renders_output_and_permission`, next to the source, with a mocked `invoke`. It also covers the ended state.

### End-to-end (T5)

- **C-77:** Test `c77_acp_fake_session`.
  - **Setup:**
    - the e2e build compiles the app with `--features e2e-fake-acp`;
    - it builds `cargo build -p colmena-acp --features fake-agent --bin colmena-acp-fake`;
    - it starts the app with `COLMENA_ACP_FAKE_AGENT` set to that binary's absolute path.
  - **Steps:**
    1. The test creates a temporary folder with `git init`, then starts the `fake` profile on it and sends a prompt.
    2. `hello from fake` appears in `acp-output`.
    3. The test clicks the `reject_once` button in `acp-permission`.
    4. Within 5 seconds, a `bus-row` whose `data-agent-id` starts with `fake:` shows `permission_resolved`.

### Manual check

- **C-78:** With Grok Build and OpenCode installed and logged in, run a session with each one in a real worktree. Each session shows its tool events in the bus and its reply in `acp-output`, and a permission request can be both allowed and rejected.
  - This is a manual criterion.
  - The orchestrator lists it in `docs/specs/manual-criteria.md`, which feature 011 T4 creates.
  - The T4 PR records the agent versions used.

## Out of scope

- `authenticate` and logging in from Colmena. In v1, the user logs in once from a terminal.
- Giving agents `fs/*` or `terminal/*` from Colmena. That comes later, once Colmena has terminals of its own.
- `session/load`, `session/resume`, modes, config options, slash commands, and images or audio in prompts.
- Gemini CLI, Copilot CLI and other ACP agents. Adding one takes a new profile row and a manual check.
- Answering permissions automatically ("always allow" in Colmena). The agent keeps its own "always" choices.
- Containers and sandboxing, which come in v2. A Job Object that also kills agents when the app crashes comes later (see `plan.md`).
- Linking a session to a task and to a worktree from spec 004: feature 007.
- Storing events or transcripts on disk.
