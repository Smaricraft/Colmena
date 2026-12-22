# Feature 014: In-app terminal, agent chat and diff

- **Status:**
  - T1 and T2 (core) need feature 003 T1 (the core crate with its event bus) and feature 004 (worktrees) to be merged.
  - T3 needs feature 007 T2 (the Claude Code launcher).
  - T4 can start now: feature 009 T4 (`AgentPanel`) is the only dependency, and it is in review.
  - T5a needs T1, T3, T4 and feature 007 T3. T5b needs T2, T4, T5a and feature 006 T4.
  - T6 needs T5a and T5b.
- **Stories:** US-04 (follow one agent closely: its terminal, its chat and its changes).
- **Decisions:** decision 0005 (ConPTY through `portable-pty`, with a Job Object per session). This spec replaces feature 007's console window for Claude Code (C-85, C-87, C-90).

## Summary

The v1 gate says that Colmena builds Colmena with no external terminal. This feature adds the three views that are still missing from the Agent panel of feature 009:

- **Terminal:** a real terminal inside the app, over a ConPTY in the core. Claude Code runs there, instead of in its own console window. Each task can also open a plain PowerShell in its worktree.
- **Chat:** the prompt box and the replies of an ACP agent (Grok Build, OpenCode), moved from feature 006's minimal panel into the Agent panel.
- **Diff:** what the agent has changed in its worktree, compared with where its branch started.

The rules that matter most:
- **The webview never chooses what runs.** A terminal is opened for a task, and the core picks the program: Claude Code for a `claude-code` task, or the fixed PowerShell for a shell. The working directory is always the task's worktree, taken from the task record.
- **Terminal bytes are private.** They never go on the event bus, into event storage or into a log, at any level. A session's buffer is cleared when it closes.
- **The reader never blocks.** A slow screen loses its live feed and catches up from the buffer. It never slows down the agent.
- **Closing Colmena stops its terminals.** A Claude Code session in the app does not outlive the app. This differs from feature 007's console window, which stayed open.

Only the terminal is part of the v1 gate. Chat and diff are wanted for v1, but they do not block the gate.

## Trust model

- **The repository and its worktrees:** the user's own (feature 004). Diff still treats repository config as hostile, because git can run programs from config (`core.fsmonitor`, external diff drivers, text converters).
- **The webview:** trusted to show output and to send keystrokes, as in feature 006. It can type into Claude Code's terminal, and Claude Code can run commands (`!` mode), so a compromised webview could already run commands there. The plain shell adds little to that. What protects the user is the webview itself: CSP, no remote content, and agent output shown as plain text or through xterm with no links. A shell opens only after a user action, never by itself.
- **Agent output:** untrusted. In the terminal, xterm.js renders it to a canvas or DOM text, never as HTML. Links are not detected or clickable, and clipboard escape sequences (OSC 52) are ignored. In the chat and diff views, it is plain text.

## Acceptance criteria

### Terminals in the core (T1)

- **C-135: Starting a session.** A new module, `colmena_core::pty`, holds a `PtyManager`.
  - **`PtyManager::spawn(spec: PtySpec) -> Result<PtyId, PtyError>`**, with `PtySpec { program: PathBuf, args: Vec<OsString>, cwd: PathBuf, env: Vec<(OsString, OsString)>, cols: u16, rows: u16 }`.
    - `program` must be an absolute path to an existing file. A relative path or a missing file gives `BadProgram`. The core never looks the program up in `PATH`; callers resolve it first.
    - `cwd` must be an absolute path to an existing folder, or the error is `BadCwd`.
    - `cols` must be 20 to 500 and `rows` 5 to 200, or the error is `BadSize`.
    - `env` is added to the inherited environment. Keys that are empty or contain `=` or NUL give `BadEnv`.
    - At most 16 sessions are live at once. One more gives `TooManySessions`.
  - **`PtyId`** is an opaque, random id (128 bits, shown as 32 hex digits). It is never reused in the life of the process.
  - **Windows:** the session runs on a ConPTY through the `portable-pty` crate, behind a small internal trait so it can be swapped without changing the module's API (decision 0005). Before the child process can start its own children, it is put in a new Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`. There is a small window where a grandchild started at once could escape the job. The spec accepts it and the code documents it.
  - **Other systems:** `portable-pty`'s Unix PTY, for tests only, as in feature 007.
  - Tests: `c135_spec_validation` (every error above), `c135_session_cap`, `c135_ids_unique`, `c135_env_and_cwd` (a test program prints its working directory and one variable).

- **C-136: Input and size.**
  - `write(id, bytes)` writes up to 64 KiB per call. More gives `WriteTooLarge`. The UI splits longer pastes.
  - `resize(id, cols, rows)` uses the C-135 limits.
  - An unknown or closed id gives `UnknownSession` for every call.
  - Tests: `c136_write_reaches_child` (a test program echoes its input), `c136_write_cap`, `c136_resize_limits`, `c136_unknown_session`.

- **C-137: Output, buffer and subscribers.**
  - **Reader:** one thread per session reads the PTY output and never blocks on anyone else.
    - It appends what it reads to the session's buffer, which keeps the last 1 MiB. When the buffer trims, it cuts at the first line feed after the cut point, so it never starts inside a line. If no line feed is found within 4 KiB of the cut point, it cuts at the next UTF-8 character boundary.
    - It batches what it reads into chunks for subscribers. A chunk is sent after 16 ms or at 64 KiB, whichever comes first.
  - **`subscribe(id) -> Subscription`:** the snapshot of the buffer and the registration of the subscriber happen under one lock, so no byte is lost or sent twice between them. The subscription yields `Replay(bytes)` once, then `Data(bytes)` chunks, then `Exited(code)`.
  - **Backpressure:** each subscriber has a bounded queue of 256 chunks. When it is full, the subscriber is dropped and its last item is `Overflow`. The reader carries on. The UI then subscribes again and gets a fresh replay.
  - **Several subscribers** may watch one session. Dropping a subscription does not stop the session.
  - Tests: `c137_replay_then_live` (no gap and no duplicate under a fast-printing program), `c137_buffer_cap_cuts_at_line`, `c137_buffer_cut_without_newline_is_utf8_safe`, `c137_slow_subscriber_overflows_reader_continues`, `c137_two_subscribers`.

- **C-138: Exit and stop.**
  - **Exit:** the manager waits on the child process. When it exits, it closes the pseudoconsole, keeps reading until the output pipe ends so the last lines are not lost, and then sends `Exited(code)` to every subscriber. The reader keeps draining while the pseudoconsole closes, because `ClosePseudoConsole` can hang on older Windows 10 builds if nobody reads.
  - **`kill(id)`** ends the whole process tree by closing the Job Object, then follows the same exit path. Killing an exited session is not an error.
  - **`exit_status(id) -> Option<i32>`** and **`wait_exit(id)`**, so callers such as feature 007's run state can follow the session.
  - **Shutdown:** `PtyManager::shutdown()` kills every session. Dropping the manager does the same.
  - **Process helpers:** the generic `kill_tree(pid)` that feature 006 C-73 put in `colmena_acp::process` moves to `colmena_core::process`. `colmena_acp` re-exports it, so feature 006 and 007 callers do not change.
  - Tests: `c138_last_output_not_lost` (a program prints 1,000 lines and exits at once, and every line arrives), `c138_kill_ends_grandchildren` (Windows only: a program starts a child that sleeps, and after `kill` neither process is alive), `c138_exit_code`, `c138_shutdown_kills_all`.
  - Tests never compare exact output bytes on Windows, because ConPTY redraws and adds its own control sequences. They search the output for marker text.

- **C-139: Privacy.**
  - Terminal bytes are never written to the event bus, event storage, or any log or trace at any level.
  - When a session ends and its last subscriber is gone, its buffer is freed. After `kill`, `subscribe` gives `UnknownSession`.
  - **Events:** the manager publishes no events itself. Callers publish the task's state changes, as in feature 007.
  - Test `c139_no_bytes_in_logs` runs a session that prints a marker with a test log subscriber installed, and checks that the marker never appears in the captured logs.

### Diff in the core (T2)

- **C-140: Computing a diff.** `WorktreeManager::diff(worktree: &Path, base_ref: &str) -> Result<WorktreeDiff, WorktreeError>`.
  - `worktree` must be a worktree of this repository, as in C-34. Otherwise the error is `NotAWorktree`.
  - **What it compares:** the working tree, including uncommitted and staged changes, against the merge base of `HEAD` and `base_ref`. `base_ref` is resolved as in C-38. A missing merge base gives `NoMergeBase`.
  - **Safe git calls:** everything in C-38, plus these flags on every call: `-c core.fsmonitor=false`, `-c core.quotepath=off`, `-c diff.external=`, and `--no-ext-diff --no-textconv --no-color`. Every call runs with `current_dir` set to the worktree.
  - **Exact layouts:**
    - `git … merge-base -- HEAD <sha>`;
    - `git … diff --no-ext-diff --no-textconv --no-color -z --numstat <base> --`, to list changed files;
    - `git … diff --no-ext-diff --no-textconv --no-color <base> --`, for the text;
    - `git … ls-files --others --exclude-standard -z`, for new files git does not track yet.
  - Tests: `c140_working_tree_vs_merge_base` (committed, staged and unstaged changes all show), `c140_untracked_listed`, `c140_not_a_worktree`, `c140_fsmonitor_never_runs` (a repo config sets `core.fsmonitor` to a script that writes a file, and the file never appears), `c140_external_diff_never_runs` (the same, with `diff.external` and a `textconv` driver in `.gitattributes`).

- **C-141: The diff result.** `WorktreeDiff { base: String, files: Vec<DiffFile>, untracked: Vec<String>, text: String, truncated: bool }`.
  - `DiffFile { path: String, added: Option<u32>, removed: Option<u32>, binary: bool }`. Binary files (`-` in `--numstat`) have `binary: true` and no counts.
  - `text` holds at most 2 MiB. If git prints more, the text is cut at the last UTF-8 character boundary before the limit, and `truncated` is true. Bytes that are not valid UTF-8 are replaced with U+FFFD.
  - At most 2,000 files and 2,000 untracked paths are kept. The rest set `truncated`.
  - Paths come from the `-z` output, so names with spaces, quotes or new lines are exact.
  - Tests: `c141_binary_file`, `c141_text_truncated_on_char_boundary`, `c141_file_cap`, `c141_odd_paths`.

### Claude Code command (T3)

- **C-142: Building the command.** The launcher of feature 007 (C-85) gains `ClaudeLauncher::build_command(task: &TaskRecord, options: &LaunchOptions) -> Result<LaunchCommand, LaunchError>`, with `LaunchCommand { program: PathBuf, args: Vec<OsString>, cwd: PathBuf, env: Vec<(OsString, OsString)> }`.
  - It applies every C-84 and C-85 rule: the settings file, the duplicate-hooks check, the `UnsafeArgument` check, `COLMENA_TASK` and `COLMENA_PIPE`.
  - `program` is always absolute. When `claude` resolves to a `.cmd` or `.bat` file, `program` is `cmd.exe` from the system folder (found with `GetSystemDirectoryW`, never from `PATH`), and the arguments are `/d /s /c` followed by one string with the quoted `.cmd` path and its arguments. The `UnsafeArgument` check keeps this safe.
  - `launch` (the console window of C-85) uses `build_command` too, so the two paths cannot drift.
  - Tests: `c142_command_matches_launch` (same program, arguments and environment as `c85_launch_args_and_env`), `c142_cmd_shim_wrapped`, and every existing `c84_*` and `c85_*` test still passes.

### Presentational parts (T4)

These live in `@colmena/office`, with the same rules as feature 009: they take view-model props, never import the contracts or Tauri, and render agent text as plain text.

- **C-143: `TerminalView`.** It takes `{ subscribe(onChunk: (bytes: Uint8Array) => void, onReset: () => void): () => void, write(data: string): void, onResize(cols: number, rows: number): void, exited?: { code: number | null } }`.
  - It uses `@xterm/xterm` with the fit addon only. No link addon, no web links, no clipboard addon, and `allowProposedApi: false`.
  - **Output:** each chunk goes through `terminal.write(bytes, callback)`. While more than 1 MiB is waiting for its callback, new chunks wait in a local queue, so a flood does not freeze the page.
  - **Reset:** `onReset` clears the screen before a fresh replay arrives (after an overflow).
  - **Input:** key data goes to `write`. A paste longer than 16,000 characters is sent in pieces of at most 16,000 characters, in order.
  - **Size:** the fit addon measures the panel. `onResize` is called once on mount and after each size change, debounced to 100 ms.
  - **Exit:** when `exited` is set, a line under the terminal says `Process exited with code <code>` (or `Process ended` with no code), and input is disabled.
  - The component is `data-testid="terminal-view"`.
  - Tests (with xterm mocked where jsdom cannot render): `c143_chunks_written_in_order`, `c143_flow_control_queue`, `c143_long_paste_split`, `c143_resize_debounced`, `c143_exit_line`, `c143_no_link_addon` (only `FitAddon` is loaded).

- **C-144: `ChatPanel`.** It takes `{ turns: ChatTurn[], busy: boolean, onSend(text: string): void, onCancel(): void, disabledReason?: string }`, with `ChatTurn { id: string, prompt: string, reply: string, ended?: string, truncated?: boolean }`.
  - Each turn shows the prompt, the reply as plain text (no Markdown, no HTML), and the end line when `ended` is set. A truncated turn adds `(part of the reply was dropped)`.
  - The prompt box takes 1 to 16,000 characters, counted as JavaScript string length. `Send` is disabled when the box is empty, when it is over the limit, or while `busy`. `Cancel` shows only while `busy`.
  - When `disabledReason` is set, the box is replaced by that text.
  - Permission requests do not appear here. They keep using feature 009's banner and `onOpenPermission`.
  - The component is `data-testid="chat-panel"`, and each turn is `data-testid="chat-turn"`.
  - Tests: `c144_turns_plain_text`, `c144_send_rules`, `c144_cancel_only_when_busy`, `c144_disabled_reason`.

- **C-145: Diff view.**
  - **`parseUnifiedDiff(text: string): DiffFileView[]`** is a pure function. Each file has `{ path, hunks: { header, lines: { kind: "add" | "del" | "ctx" | "meta", text }[] }[] }`. It reads `diff --git` headers, `+++`/`---`, `@@` lines and `Binary files … differ`. Unknown lines become `meta`. It never throws. It stops at 500 files and 20,000 lines in total, and then adds one `meta` line `Diff cut here`.
  - **`DiffView`** takes `{ files: DiffFileSummary[], text: string, untracked: string[], truncated: boolean, loading?: boolean, error?: string, onRefresh(): void }`, where `DiffFileSummary` mirrors C-141's `DiffFile`.
    - A list of changed files with `+N −M` (or `binary`), then each file's hunks, then a section `New files` with the untracked paths.
    - Added and removed lines are marked by both colour and the leading `+` or `−`, so colour is not the only cue.
    - When `truncated` is true, a notice says `This diff is too large and was cut.`
    - States in this order: loading, then error, then `No changes yet.` when there are no files and no untracked paths.
  - The component is `data-testid="diff-view"`.
  - Tests: `c145_parse_basic`, `c145_parse_binary_and_rename`, `c145_parse_caps`, `c145_parse_never_throws` (random input), `c145_view_states`, `c145_truncated_notice`.

- **C-146: Agent panel slots.** `AgentPanel` (feature 009, C-99) gains two optional props, `chat?: ReactNode` and `diff?: ReactNode`.
  - The tab order is Activity, Chat, Terminal, Diff. A tab shows only when its slot is given; Activity always shows.
  - The keyboard rules of C-99 apply to every tab that shows.
  - Tests: `c146_tab_order`, `c146_tabs_only_with_slots`, and the existing `c99_*` tests still pass.

### Terminals in the app (T5a)

- **C-147: Terminal commands.** The app holds one `PtyManager` in `AppState` and calls `shutdown` on exit.
  - **Commands:**
    - `term_open(repo, task, kind: "agent" | "shell", on_output: Channel) -> Result<String, String>` returns the `PtyId`. It subscribes the channel to the task's session of that kind, and starts the session first if it is not running.
      - `agent` is only for a `claude-code` task. For an ACP task it gives `This agent has no terminal`.
      - `shell` starts `powershell.exe` from the system folder (`<system>\WindowsPowerShell\v1.0\powershell.exe`), with `-NoLogo`, in the task's worktree. It is never resolved from `PATH`. Each task has at most one shell.
    - `term_write(id, data: String)` (up to 64 KiB as UTF-8), `term_resize(id, cols, rows)`, `term_close(id)` (kills the session).
    - An id that the app did not create for an open repository gives `Unknown terminal`.
  - **The channel** sends raw bytes (`InvokeResponseBody::Raw`), never a JSON array of numbers. Each message is one tagged frame: a one-byte tag (`0` replay, `1` data, `2` exited, `3` overflow) followed by the payload (the bytes, or the exit code as a 4-byte little-endian signed integer, with `i32::MIN` for no code).
  - **Permissions:** each command gets its own permission file. The C-08 allow-list grows by exactly `allow-term-open`, `allow-term-write`, `allow-term-resize` and `allow-term-close`.
  - The TypeScript side decodes the frames in one small function with its own tests.
  - Tests in `src-tauri`: `c147_open_agent_and_shell`, `c147_agent_terminal_only_for_claude`, `c147_unknown_terminal`, `c147_frame_encoding`, the updated `c08_capabilities_minimal`. In the webview: `c147_decode_frames`.

- **C-148: Claude Code in a terminal.** Starting a `claude-code` task (C-87 `task_create` and `task_start`) spawns `build_command`'s command in a PTY of 120 columns by 30 rows, instead of a console window.
  - **Run state** (C-87) follows the PTY: `Running` while it runs, `Stopped` when it exits. A Claude Code session that exits within 10 seconds gives `Failed { reason: "Claude Code exited right after starting. Open its terminal to see why." }`. Its output stays in the buffer, so the terminal tab still shows it until the task is started again or removed.
  - `task_stop` and `task_remove` kill the PTY.
  - **Fallback:** while the manual criterion C-153 has not passed, setting `COLMENA_CLAUDE_CONSOLE=1` uses the old console window. The orchestrator removes this option in a follow-up once C-153 passes.
  - The task row (C-87) no longer says that Claude Code runs in its own window.
  - Tests: `c148_claude_task_runs_in_pty` (with `colmena-fake-claude`, which now also prints a marker and waits for input), `c148_quick_exit_failed_keeps_output`, `c148_stop_kills_pty`, `c148_console_fallback_env`.

- **C-149: The terminal tab.** The Agent panel passes a `terminal` slot (C-99) for every task.
  - For a `claude-code` task, it shows two buttons, `Claude Code` and `Shell`, and opens the agent terminal by default.
  - For an ACP task, it shows only `Shell`.
  - A shell opens only when the user presses `Shell`. It is never opened by itself.
  - When the channel reports overflow, the view resets and calls `term_open` again for a fresh replay.
  - Test: `c149_terminal_slot` (component test with a mocked `invoke`).

### Chat and diff in the app (T5b)

- **C-150: Diff command.** `task_diff(repo, id) -> Result<DiffView, String>` calls C-140 for the task's worktree and base ref, and returns C-141's fields. It runs off the main thread. Errors reach the webview as short strings and never include git's stderr.
  - The Agent panel's `diff` slot shows `DiffView`. It loads when the Diff tab is first opened and when the user presses `Refresh`. It never polls on its own.
  - Permission file `allow-task-diff`, added to the C-08 allow-list.
  - Tests: `c150_task_diff`, `c150_unknown_task`, and a component test `c150_diff_slot_loads_on_open`.

- **C-151: Chat in the Agent panel.** For a task with an ACP profile, the Agent panel's `chat` slot shows `ChatPanel`, fed by the task's 006 session (`acp_prompt`, `acp_cancel` and the `AcpOutput` channel).
  - Turns are kept in memory only, at most 200 per task. They are lost when the app closes.
  - For a `claude-code` task there is no Chat tab. Claude Code is used through its terminal.
  - When the session has ended, `disabledReason` is the C-76 ended text.
  - Feature 006's minimal `acp-panel` (C-76) is removed from the shell. Its e2e test is updated in T6.
  - Test: `c151_chat_slot` (component test with a mocked `invoke` and channel).

### End-to-end (T6)

- **C-152:** With the e2e build (`e2e-fake-acp`, plus the fake Claude binary):
  1. Create a `claude-code` task. The Terminal tab shows the fake Claude's marker. Typing a line makes the fake echo it back.
  2. Open a shell, run `echo colmena-e2e`, and see the output.
  3. Change a file in the worktree from the shell. The Diff tab, after `Refresh`, lists that file.
  4. Create a `fake` ACP task, send a prompt from the Chat tab, and see the reply.
  5. Stop the Claude task. The terminal shows `Process exited`.
  - The test migrates any use of the old `acp-panel`.

### Manual check

- **C-153:** On Windows, with Claude Code installed and logged in:
  - a `claude-code` task runs Claude Code interactively in the Terminal tab, with colours, arrow keys and resizing working;
  - its hook events arrive in the office (feature 009);
  - closing Colmena ends that Claude Code session.

  The orchestrator adds this to `docs/specs/manual-criteria.md`. The T5a PR records the Claude Code version used. C-153 replaces C-90.

## Out of scope

| Item | Where it goes |
| --- | --- |
| Keeping terminals alive across an app restart | Not planned. Sessions end with the app. |
| Several shells per task, tabs inside the terminal, split panes | Later |
| Other shells (cmd, Git Bash, pwsh 7) and a shell setting | Later. v1 uses only Windows PowerShell from the system folder. |
| Clickable links in the terminal | Not planned, for safety |
| Chat history saved to disk, Markdown rendering of replies | Later |
| Diffs against other refs, staging or reverting from the diff view | Later |
| Terminal search and copy-on-select settings | Later |
| A newer `conpty.dll` shipped with the app | Decision 0005 keeps it open, if Windows 10 ConPTY proves too weak. |
