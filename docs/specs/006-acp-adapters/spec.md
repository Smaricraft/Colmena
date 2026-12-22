# Feature 006: ACP adapters for Grok Build and OpenCode

- **Status:**
  - Draft. T1 and T2 are ready once feature 002 (contracts) is merged.
  - T3 also needs feature 003 T2, which adds `subscribe_bus` and the `bus-row` UI.
- **Stories:** US-02, plus the first step of US-04: send a prompt and read the reply.
- **Decisions:** 0003 (event format). The choice to run the adapter inside the app is explained in `plan.md`.
- **Protocol:** [Agent Client Protocol](https://agentclientprotocol.com) version 1, stdio transport.

## Summary

Colmena becomes an ACP **client**. It starts an agent such as Grok Build or OpenCode as a child process in a folder the user chooses, and talks to it over stdio with JSON-RPC.

Three things come back from the agent, and each goes somewhere different:
- what the agent does becomes contract `Event`s with `source: acp`, published on the event bus like the hook events of feature 005;
- the reply text goes to the UI over a local channel, and is never stored in an event;
- permission requests go to the user, who allows or rejects each one.

The rules that matter most:
- the agent is an untrusted program. Everything it writes is parsed defensively and with limits, and a broken or hostile agent can never crash or freeze Colmena;
- an event never carries file contents, prompts, reply text, tool titles, commands or URLs;
- Colmena never says yes to a permission request on its own;
- in v1 Colmena gives the agent no file system or terminal access of its own. The agent uses its own tools.

## Trust model

- **The agent process:** untrusted output. It runs as the same Windows user, so it can already do anything that user can. Colmena does not try to sandbox it, which is feature v2's containers. Colmena only makes sure the agent's output cannot harm the app, and that its own events stay private.
- **The webview:** it can only start the fixed launch profiles of C-73, never an arbitrary program.

## Acceptance criteria

Criterion ids continue from feature 011. Every criterion needs a test whose name or doc comment contains its id.

### Protocol client (T1)

- **C-67: Crate and wire types.** `adapters/acp/` is the Rust library crate `colmena-acp`. It depends on `colmena-contracts`, and has no `unsafe` code and no dependency on `colmena-core`.
  - **Framing:** JSON-RPC 2.0 messages, one per line, UTF-8, ended by `\n`. A trailing `\r` is stripped before parsing. Outgoing lines are made by `serde_json` and so never contain a newline.
  - **Types:** serde types for the subset of ACP v1 in this spec. Unknown fields are ignored. An unknown enum value maps to an `Unknown` variant, or to `other` for a tool kind, and never fails the whole message.
  - Tests:
    - `c67_round_trip_messages`, with fixture lines for each request, response and notification this spec uses, taken from the ACP docs;
    - `c67_unknown_fields_and_variants`;
    - `c67_crlf_and_blank_lines`, where blank lines are skipped.

- **C-68: Handshake and session.** `AcpClient::connect(reader, writer, options)` works over any `AsyncRead` and `AsyncWrite`, so tests need no process.
  - **`initialize`:** sends `protocolVersion: 1`, `clientInfo { name: "colmena", version }`, and `clientCapabilities` with `fs.readTextFile: false`, `fs.writeTextFile: false` and `terminal: false`.
    - A reply with a `protocolVersion` other than 1 fails with `UnsupportedVersion { agent }`.
    - There is no reply within 30 seconds: `Timeout`.
  - **`session/new`:** sends the session folder as `cwd` and `mcpServers: []`. Feature 008 adds Colmena's MCP server here.
    - An error `-32000` fails with `AuthRequired`. Colmena does not call `authenticate` in v1, and the UI tells the user to log in once from a terminal.
    - There is no reply within 60 seconds: `Timeout`.
  - **`session/prompt`:** sends one `text` content block. Only one turn may run at a time per session; a second call fails with `Busy`.
    - It has no timeout, because turns can be long.
    - It ends with the agent's `stopReason`: `end_turn`, `max_tokens`, `max_turn_requests`, `refusal` or `cancelled`. An unknown value is kept as `Unknown`.
  - **Cancelling:** `cancel()` sends the `session/cancel` notification and answers every pending permission request with `{"outcome":"cancelled"}`. If the prompt reply has not arrived 10 seconds later, the session is closed with `CancelTimeout`.
  - **Ids:** request ids are increasing integers. A response with an unknown id is ignored and counted.
  - Tests:
    - `c68_initialize_and_new_session`, which checks the exact capabilities sent;
    - `c68_rejects_other_version`;
    - `c68_auth_required`;
    - `c68_handshake_timeouts`, using tokio's paused clock;
    - `c68_prompt_stop_reasons`;
    - `c68_second_prompt_is_busy`;
    - `c68_cancel_answers_pending_permissions`;
    - `c68_cancel_timeout_closes`.

- **C-69: Requests from the agent.**
  - **`session/request_permission`:** passed to the session's owner as a `PermissionRequest`, with:
    - a local `request` id, a UUID v7;
    - the `toolCallId`;
    - the tool kind;
    - the title, which stays local (C-72);
    - the options, each with `optionId`, `name` and `kind`.
  - **Answering:** the owner answers with `answer_permission(request, option_id)`.
    - The `option_id` must be one of that request's options, or the call fails with `UnknownOption`.
    - The reply is `{"outcome":{"outcome":"selected","optionId":…}}`.
    - An unknown or already answered `request` fails with `UnknownRequest`.
  - **No answer in time:** with no answer after 5 minutes, the client picks the first option whose kind is `reject_once`, or answers `cancelled` if there is none. It never picks an `allow_*` option by itself, and never `reject_always`, because that choice lasts beyond the session.
  - **Too many at once:** at most 16 permission requests may be pending per session. A 17th is answered `cancelled` straight away.
  - **Every other request** is answered with error `-32601`, including `fs/read_text_file`, `fs/write_text_file` and `terminal/*`, which Colmena does not advertise. Unknown notifications are ignored.
  - Tests:
    - `c69_permission_round_trip`;
    - `c69_unknown_option_rejected`;
    - `c69_timeout_picks_reject_once_or_cancelled`;
    - `c69_never_auto_allows`, where the only options are `allow_once` and `allow_always`, and the answer is `cancelled`;
    - `c69_pending_cap`;
    - `c69_fs_and_terminal_get_method_not_found`.

- **C-70: Limits and bad agents.** None of these crashes, panics or blocks the client. Each one ends the session with a clear `AcpError`, or is ignored and counted.
  - **Long lines:** a line over 4 MiB is detected while reading, never after the whole line has been allocated, and it closes the session with `LineTooLong`.
  - **Bad lines:** a line that is not valid JSON-RPC is ignored and counted. After 100 such lines in one session, the session closes with `TooManyBadLines`.
  - **Agent exits:** if the agent closes stdout or exits during a request, that request fails with `AgentExited`. It does not hang.
  - **Writes:** writes to the agent have a 5-second deadline, so an agent that stops reading cannot block Colmena. When it passes, the session closes with `WriteTimeout`.
  - **Order:** the notifications of one session reach the owner in the order they were read.
  - Tests:
    - `c70_line_too_long`;
    - `c70_bad_lines`, which covers invalid JSON, invalid UTF-8, a JSON array batch and a response without `id`;
    - `c70_agent_exits_mid_request`;
    - `c70_agent_stops_reading`;
    - `c70_notifications_in_order`.

### Mapping, privacy and processes (T2)

- **C-71: Mapping to events.** `SessionMapper` turns what the client sees into contract events. Every event it makes is accepted by `parse_event`.
  - **Fields of every event:**
    - `source: acp`, a new UUID v7 `id`, and the current `time`;
    - `agent.id` is `<profile>:<session>`, where `<session>` is a UUID v7 that Colmena makes when the session starts. The agent's own `sessionId` is never used in ids, because it is untrusted;
    - `agent.kind` and `agent.name` come from the profile (C-73);
    - `worktree` is the session folder, omitted when it is longer than 255 characters;
    - `branch` is read from the folder's git `HEAD` file, with the same rules as C-46.

  | What happens | `kind` | `activity` | `tool` |
  | --- | --- | --- | --- |
  | session created | `session_started` | `idle` | — |
  | `agent_message_chunk` that starts a new message | `note` | `planning` | — |
  | `agent_thought_chunk` that starts a new thought | `note` | `planning` | — |
  | `tool_call`, the first time its `toolCallId` is seen | `tool_started` | by tool kind | see below |
  | `tool_call` or `tool_call_update` with `status: completed`, once per `toolCallId` | `tool_finished` | by tool kind | see below |
  | `tool_call` or `tool_call_update` with `status: failed`, once per `toolCallId` | `error` | `failed` | see below |
  | `plan` | `note` | `planning` | — |
  | `current_mode_update` | `note` | `idle` | — |
  | `session/request_permission` | `permission_requested` | `waiting_permission` | see below |
  | permission answered, by the user, a timeout or a cancel | `permission_resolved` | `idle` | see below |
  | prompt reply with a `stopReason` | `note` | `idle` | — |
  | prompt or session fails with an error | `error` | `failed` | — |
  | session closed, or the agent process exited | `session_ended` | `idle` | — |

  - **Starting a new message:** a chunk starts a new message when its `messageId` differs from the last chunk's, or when it has no `messageId` and the previous update of the session was something else.
  - **No events for:** `user_message_chunk`, `available_commands_update`, `usage_update`, `session_info_update`, `config_option_update` or unknown updates. They are counted.
  - **Activity by tool kind:**
    - `read`, `search` and `fetch` give `reading`;
    - `edit`, `delete` and `move` give `editing`;
    - `execute` gives `running`;
    - `think` and `switch_mode` give `planning`;
    - `other` and unknown kinds give `running`.
  - **`tool`:** the ACP `name` when it matches `^[A-Za-z0-9._:-]{1,64}$`, or else the tool kind, for example `edit`.
  - **Exit after an error:** if the agent process exits with a non-zero code or is killed, `session_ended` follows an `error` event.
  - **Tracked tool ids:** at most 10,000 per session. When the limit is reached, the oldest are forgotten. A forgotten id that comes back can repeat a `tool_started`, which is accepted.
  - Tests:
    - `c71_maps_<row>`, one per table row, using fixture lines in `adapters/acp/tests/fixtures/`;
    - `c71_message_coalescing`;
    - `c71_tool_kind_activity`;
    - `c71_tool_name_rule`;
    - `c71_completed_once_per_tool_call`;
    - `c71_ids_ignore_agent_session_id`.

- **C-72: Privacy.** Event `text` is built only from the values below. Control characters are then removed, and the text is cut to 500 characters.
  - **Tools** (`tool_started`, `tool_finished`, `error` for a tool, `permission_requested`, `permission_resolved`):
    - for kinds `read`, `edit`, `delete` and `move`, the text is the kind and the path of the first entry in `locations`, for example `edit: src/main.rs`. The path follows C-47: relative to the session folder when it is lexically inside it, and only the file name otherwise;
    - for every other kind, or when there are no `locations`, the text is the kind alone.
    - `permission_resolved` adds the outcome: `allowed`, `rejected` or `cancelled`. The outcome comes from the chosen option's kind, never from its name.
  - **Fixed texts:**

    | Event | `text` |
    | --- | --- |
    | session started | `Session started` |
    | message | `Agent message` |
    | thought | `Thinking` |
    | `plan` | `Plan updated (<n> entries)` |
    | `current_mode_update` | `Mode changed` |
    | prompt reply | `Turn ended: <stopReason>` |
    | errors | `<AcpError variant>`, for example `Prompt failed (code -32603)` |
    | session ended | `Session ended` or `Agent exited (code <n>)` |

  - **Never in an event:**
    - tool `title`, `rawInput`, `rawOutput` or `content`, including diffs;
    - message, thought or plan text;
    - the prompt;
    - permission option names;
    - the agent's stderr;
    - error `message` or `data` from JSON-RPC errors.
  - **Local output:** what the agent says reaches the UI as `AcpOutput`, separate from events. `AcpOutput` is never published on the bus or stored. It is one of:
    - `AgentText { message, text }`, from `text` blocks of `agent_message_chunk`. Other block types give `[image]`, `[audio]` or `[resource]`;
    - `Permission(PermissionRequest)`;
    - `PermissionClosed { request }`;
    - `TurnEnded { stop_reason }`;
    - `Ended { reason }`.
  - **Rules for local text:**
    - ANSI escape sequences and control characters other than `\n` and `\t` are removed;
    - a permission title is cut to 200 characters;
    - at most 4 MiB of `AgentText` is forwarded per turn. Then one `[output truncated]` item is sent, and the rest of the turn's text is dropped.
  - Test `c72_no_secrets_in_events`: no serialized event contains `SECRET123` when it appears in any of these:
    - a tool `title`, `rawInput`, `rawOutput`, a `content` text block or a diff;
    - a message chunk, a thought chunk or a plan entry;
    - the prompt;
    - a permission option name;
    - stderr;
    - an error `message` or `data`;
    - a location outside the folder (`C:\SECRET123\x.txt`), and `<folder>\..\SECRET123\x.txt`.
  - Test `c72_local_output_rules`: covers ANSI removal, non-text blocks, the title cut and the 4 MiB cap.

- **C-73: Launch profiles and processes.** `AcpSession::start(profile, folder, sink)` starts the agent and runs C-68's handshake.
  - **Profiles** are fixed in code. The webview names a profile by id, and never sends a program or arguments:

    | Profile id | Program | Arguments | `agent.kind` | `agent.name` |
    | --- | --- | --- | --- | --- |
    | `grok-build` | `grok` | `agent stdio` | `grok_build` | `Grok Build` |
    | `opencode` | `opencode` | `acp` | `opencode` | `OpenCode` |
    | `fake` | value of `COLMENA_ACP_FAKE_AGENT` | none | `other` | `Fake ACP agent` |

    - The `fake` profile exists only when the app process was started with `COLMENA_ACP_FAKE_AGENT` set to an absolute path of an existing file. It is read once at start-up.
  - **Finding the program:** it is looked up on `PATH`, with `PATHEXT` on Windows, using the `which` crate. If it is not found, the error is `AgentNotInstalled { program }`.
    - npm installs often resolve to a `.cmd` file. That is allowed, because the arguments are constants with no user input.
  - **Folder:** it must be an absolute path to an existing directory, or the error is `BadFolder`. The same path, with `/` turned into `\` on Windows, is the process's working directory and the ACP `cwd`.
  - **Process:**
    - stdin, stdout and stderr are piped;
    - on Windows, the process is created with `CREATE_NO_WINDOW`, so no console window flashes;
    - the environment is inherited unchanged;
    - stderr is read all the time, so the agent never blocks on a full pipe. Only the last 8 KiB is kept, for diagnostics and debug logs.
  - **Stopping:** `stop()` cancels a running turn as in C-68, closes stdin, and waits up to 3 seconds for the process to exit. After that it kills the whole process tree: with `taskkill /PID <pid> /T /F` on Windows, which also ends the `node` behind a `.cmd`, and with a kill of the process group elsewhere. Dropping an `AcpSession` does the same without waiting.
  - **Limit:** an `AcpManager` holds at most 8 sessions at once. A ninth start fails with `TooManySessions`.
  - Tests, using the fake agent of C-74:
    - `c73_profiles_are_fixed`;
    - `c73_not_installed`;
    - `c73_bad_folder`, covering a relative path, a missing path and a file;
    - `c73_stop_kills_process_tree`, where the fake agent starts a child that sleeps, and after `stop()` neither process is alive;
    - `c73_stderr_flood_does_not_block`;
    - `c73_session_cap`.

- **C-74: Fake agent and end to end.**
  - **Binary:** the crate has a binary `colmena-acp-fake`, behind the non-default feature `fake-agent` (`required-features`), so it is never built for releases.
  - **Scenarios:** it acts out the scenario named in `COLMENA_ACP_FAKE_SCENARIO`, and `basic` is the default:
    - `basic`: a message chunk with `hello from fake`, a `tool_call` of kind `edit` with a location inside `cwd`, a permission request with options `allow_once` and `reject_once`, then a `tool_call_update` that is `completed` if the answer was allow and `failed` otherwise, then `end_turn`;
    - `secrets`: puts `SECRET123` in every field listed in C-72;
    - `grandchild`, `stderr_flood`, `silent`, `crash`, `bad_version` and `auth_required`, for the tests above.
  - **End to end:** test `c74_fake_agent_to_events` starts the built fake agent through `AcpSession` with a collecting sink, sends a prompt and answers the permission with `reject_once`. It then checks:
    - the event kinds arrive in this order: `session_started`, `note`, `tool_started`, `permission_requested`, `permission_resolved`, `error`, `note`;
    - the `AgentText` output contains `hello from fake`;
    - after `stop()`, `session_ended` arrives.

### Desktop app (T3)

- **C-75: Commands.** The app holds an `AcpManager` in `AppState`. Its sink publishes events on the `EventBus` and sends `AcpOutput` to the session's Tauri `Channel`. On exit, the app stops every session.
  - **Commands:**
    - `acp_profiles() -> Vec<AcpProfileInfo>`, where `AcpProfileInfo { id, name, installed: bool }`;
    - `acp_start(profile: String, folder: String, on_output: Channel<AcpOutput>) -> Result<String, String>`, which returns the session id;
    - `acp_prompt(session: String, text: String)`. The text is 1 to 16,000 characters. It returns as soon as the prompt is sent, and the reply comes through the channel;
    - `acp_cancel(session)`;
    - `acp_stop(session)`;
    - `acp_answer_permission(session, request, option_id)`.
  - **Types:** `AcpProfileInfo` and the TypeScript mirror of `AcpOutput` are local to `apps/desktop`; they are not contracts.
  - **Permissions:** each command gets its permission file. The C-08 allow-list grows by exactly `allow-acp-profiles`, `allow-acp-start`, `allow-acp-prompt`, `allow-acp-cancel`, `allow-acp-stop` and `allow-acp-answer-permission`.
  - **Errors** reach the webview as short strings, for example `Agent not installed: grok`. They never include stderr.
  - Tests in `src-tauri`:
    - `c75_manager_in_app_state`;
    - `c75_prompt_length_limits`;
    - `c75_unknown_session`;
    - the updated `c08_capabilities_minimal`.

- **C-76: Agent panel (minimal).** The shell gets a small panel, `data-testid="acp-panel"`. The full agent panel is feature 009.
  - **Starting:**
    - a profile picker, where profiles that are not installed are disabled and marked `not installed`;
    - a folder field and a `Start` button.
  - **Talking:** for the running session, a prompt box with `Send`, plus `Cancel` and `Stop`.
  - **Output:** the reply text in `data-testid="acp-output"`, rendered as plain text, never as HTML or Markdown, and turn endings shown as a line.
  - **Permission requests:** each one opens `data-testid="acp-permission"` with the title and one button per option, labelled with the option name and its kind. Closing the dialog without choosing does not answer the request: the C-69 timeout still applies.
  - Test: a component test `c76_panel_renders_output_and_permission`, next to the source, with a mocked `invoke`.

### End-to-end (T4)

- **C-77:** Test `c77_acp_fake_session`:
  - the app starts with `COLMENA_ACP_FAKE_AGENT` set to the built `colmena-acp-fake`;
  - the test starts the `fake` profile on a temporary folder and sends a prompt;
  - `hello from fake` appears in `acp-output`;
  - the test clicks the `reject_once` button in `acp-permission`;
  - within 5 seconds, a `bus-row` whose `data-agent-id` starts with `fake:` shows `permission_resolved`.

### Manual check

- **C-78:** With Grok Build and OpenCode installed and logged in, a session with each one, in a real worktree, shows its tool events in the bus and its reply in `acp-output`, and a permission request can be allowed and rejected. This is a manual criterion: it is listed in `docs/specs/manual-criteria.md`, and the T3 PR records the agent versions used.

## Out of scope

- `authenticate` and terminal login from Colmena. In v1, the user logs in once from a terminal.
- Giving agents `fs/*` or `terminal/*` from Colmena, with editor buffers or Colmena-run terminals: later, once Colmena has terminals of its own.
- `session/load`, `session/resume`, modes, config options, slash commands, images and audio in prompts.
- Gemini CLI, Copilot CLI and other ACP agents. Adding one is a new profile row and a manual check.
- Answering permissions automatically ("always allow" in Colmena). The agent keeps its own "always" choices.
- Containers and sandboxing: v2.
- Linking a session to a task and a worktree from spec 004: feature 007.
- Storing events or transcripts on disk.
