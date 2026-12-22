# Feature 014: In-app terminal, agent chat and diff

- **Status:**
  - T1 (terminals in the core) can start now. It only adds modules to `core/`. Its `lib.rs` line conflicts with the open core PRs #28 and #30, so it rebases after them.
  - T2 (diff in the core) needs feature 004 (worktrees).
  - T3 needs feature 007 T2 (the Claude Code launcher).
  - T4 edits `AgentPanel.tsx`, so it starts once feature 009 T4 (PR #73) is merged.
  - T5a needs T1, T3, T4, feature 007 T3 and feature 009 T5 (the office as the main view). T5b needs T2, T4, T5a, feature 006 T4 and feature 007 T1 (the task record with `base_sha`).
  - T6 needs T5a and T5b.
- **Stories:** US-04 (follow one agent closely: its terminal, its chat and its changes).
- **Decisions:** decision 0005 (ConPTY through `portable-pty`, with a Job Object per session). This spec replaces feature 007's console window for Claude Code (C-85, C-87, C-90), moves feature 006's permission dialog (C-76) into the Agent panel, and adds two slots to feature 009's `AgentPanel` (C-99). Each of those criteria gets a short note pointing here.

## Summary

The v1 gate says that Colmena builds Colmena with no external terminal. This feature adds the three views that are still missing from the Agent panel of feature 009:

- **Terminal:** a real terminal inside the app, over a ConPTY in the core. Claude Code runs there, instead of in its own console window. Each task can also open a plain PowerShell in its worktree.
- **Chat:** the prompt box and the replies of an ACP agent (Grok Build, OpenCode), moved from feature 006's minimal panel into the Agent panel.
- **Diff:** what the agent has changed in its worktree, compared with where its branch started.

The rules that matter most:
- **The webview never chooses what runs.** The core picks the program: Claude Code for a `claude-code` task, or the fixed PowerShell for a shell. The working directory is always the task's worktree, taken from the task record.
- **Terminal bytes are private.** They never go on the event bus, into event storage or into a log, at any level. A session's buffer is freed when the session is removed.
- **The reader never blocks.** A slow screen loses its live feed and catches up from the buffer. It never slows down the agent.
- **Closing Colmena stops its terminals.** A Claude Code session in the app does not outlive the app. This differs from feature 007's console window, which stayed open.

Only the terminal is part of the v1 gate. Chat and diff are wanted for v1, but they do not block the gate.

## Trust model

- **The repository and its worktrees:** the user's own (feature 004). Diff still blocks the ways git runs programs from repository config that can be switched off: `core.fsmonitor`, external diff drivers and text converters.
  - **Accepted gap:** git runs a `filter.<name>.clean` program from repository config when it compares a tracked file that has a filter in `.gitattributes`. There is no general switch to stop this, because the filter names come from the repository. The gap is accepted: the worktree is the user's own repository, and the agent working in it can already run any command there. The code documents this next to the git call.
- **The webview:** trusted to show output and to send keystrokes, as in feature 006. It can type into Claude Code's terminal, and Claude Code can run commands (`!` mode), so a compromised webview could already run commands there. The plain shell adds little to that. What protects the user is the webview itself: CSP, no remote content, and agent output shown as plain text or through xterm with no links. A shell opens only after a user action, never by itself.
- **Agent output:** untrusted. In the terminal, xterm.js renders it to a canvas or DOM text, never as HTML. Links are not detected or clickable, and clipboard escape sequences (OSC 52) are ignored. In the chat and diff views, it is plain text.

## Acceptance criteria

### Terminals in the core (T1)

- **C-135: Starting a session.** A new module, `colmena_core::pty`, holds a `PtyManager`.
  - **`PtyManager::spawn(spec: PtySpec) -> Result<PtyId, PtyError>`**, with `PtySpec { program: PathBuf, args: Vec<OsString>, raw_args: Option<OsString>, cwd: PathBuf, env: Vec<(OsString, OsString)>, cols: u16, rows: u16 }`.
    - `program` must be an absolute path to an existing file. A relative path or a missing file gives `BadProgram`. The core never looks the program up in `PATH`; callers resolve it first.
    - `args` are quoted by the manager with the standard Windows (MSVC) rules.
    - `raw_args`, on Windows only, is appended to the quoted program path as is, with one space, and `args` must then be empty, or the error is `BadArgs`. It exists for `cmd.exe /d /s /c "…"` (C-142), whose quoting the MSVC rules break. If `portable-pty` cannot pass a raw command line, the internal trait's Windows implementation does this case itself (decision 0005). On other systems, `raw_args` gives `BadArgs`.
    - `cwd` must be an absolute path to an existing folder, or the error is `BadCwd`.
    - `cols` must be 20 to 500 and `rows` 5 to 200, or the error is `BadSize`.
    - `env` is added to the inherited environment. A key that is empty or contains `=` or NUL, or a value that contains NUL, gives `BadEnv`.
    - At most 16 sessions run at once. One more gives `TooManySessions`. Ended sessions (C-138) do not count.
  - **`PtyId`** is an opaque, random id (128 bits, shown as 32 hex digits). It is never reused in the life of the process.
  - **Windows:** the session runs on a ConPTY through the `portable-pty` crate, behind a small internal trait so it can be swapped without changing the module's API (decision 0005). Right after the child starts, it is put in a new Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`. There is a small window where a grandchild started at once could escape the job. The spec accepts it and the code documents it.
  - **Other systems:** `portable-pty`'s Unix PTY, for tests only, as in feature 007.
  - Tests: `c135_spec_validation` (every error above), `c135_session_cap` (an ended session frees its place), `c135_ids_unique`, `c135_env_and_cwd` (a test program prints its working directory and one variable), and the Windows-only `c135_cmd_shim_through_pty` (a real `.cmd` file in a folder whose path has a space, started through `cmd.exe /d /s /c` with `raw_args`, receives an argument that contains a space, and prints it back intact). Quotes never reach this path, because C-142's `UnsafeArgument` check rejects them first (`c142_unsafe_argument`).

- **C-136: Input and size.**
  - `write(id, bytes)` writes up to 64 KiB per call. More gives `WriteTooLarge`. Writing to an ended session gives `Ended`.
  - `resize(id, cols, rows)` uses the C-135 limits. Resizing an ended session is ignored.
  - A removed or never-known id gives `UnknownSession` for every call.
  - Tests: `c136_write_reaches_child` (a test program echoes its input), `c136_write_cap`, `c136_write_after_end`, `c136_resize_limits`, `c136_unknown_session`.

- **C-137: Output, buffer and subscribers.**
  - **Reader:** one thread per session reads the PTY output and never blocks on anyone else.
    - It appends what it reads to the session's buffer, which keeps the last 1 MiB. When the buffer trims, it cuts at the first line feed after the cut point, so it never starts inside a line. If no line feed is found within 4 KiB of the cut point, it cuts at the next UTF-8 character boundary. A cut can still fall inside an escape sequence or a full-screen app's state. The view then looks wrong until the program redraws, which the spec accepts.
    - It batches what it reads into chunks for subscribers. A chunk is sent after 16 ms or at 64 KiB, whichever comes first.
  - **`subscribe(id) -> Subscription`:** the snapshot of the buffer and the registration of the subscriber happen under one lock, so no byte is lost or sent twice between them.
    - `Subscription` is a receiver with a blocking `recv()` and a `recv_timeout(duration)`. Whoever holds it drains it on their own thread.
    - It yields `Replay(bytes)` once, then `Data(bytes)` chunks, then `Exited(code)`. Subscribing to an ended session yields `Replay` and then `Exited` at once.
  - **Backpressure:** each subscriber has a bounded queue of 256 chunks. When it is full, the subscriber is dropped and its last item is `Overflow`. The reader carries on. The caller then subscribes again and gets a fresh replay.
  - **Several subscribers** may watch one session. Dropping a subscription does not stop the session.
  - **Cursor position query:** while a session has no subscriber, the reader answers each `ESC [ 6 n` (device status report) in the output by writing `ESC [ 1 ; 1 R` to the session's input. Some Windows 10 builds stall the ConPTY at start until the query is answered. Once a subscriber is attached, the terminal on screen answers instead. The matcher keeps its state across reads, so a query split between two reads is still seen.
  - Tests: `c137_replay_then_live` (no gap and no duplicate under a fast-printing program), `c137_buffer_cap_cuts_at_line`, `c137_buffer_cut_without_newline_is_utf8_safe`, `c137_slow_subscriber_overflows_reader_continues`, `c137_two_subscribers`, `c137_no_subscriber_runs_to_exit` (a session with no subscriber starts, prints a marker and exits, and a later subscriber sees the marker in its replay), `c137_cursor_query_answered_only_without_subscriber` (including a query split across two reads).

- **C-138: Exit, stop and removal.**
  - **Exit:** the manager waits on the child process. When it exits, it closes the pseudoconsole, keeps reading until the output pipe ends so the last lines are not lost, and then sends `Exited(code)` to every subscriber. The reader keeps draining while the pseudoconsole closes, because `ClosePseudoConsole` can hang on older Windows 10 builds if nobody reads.
  - **Ended sessions:** after exit, the session is ended. It keeps its buffer and can still be subscribed to, until it is removed.
    - `exit_status(id) -> Option<i32>` gives the code of an ended session, and `None` while it runs or when the exit code is unknown.
    - `wait_exit(id)` resolves at once for an ended session.
    - At most 16 ended sessions are kept. When one more session ends, the oldest ended session is removed.
  - **`kill(id)`** ends the whole process tree by closing the Job Object, then follows the same exit path. Killing an ended session does nothing.
  - **`remove(id)`** kills the session if it still runs, frees its buffer and forgets the id. Every live subscription to it receives `Exited(None)` if it has not had an `Exited` yet, and then its receiver closes. Every later call with that id gives `UnknownSession`.
  - **Shutdown:** `PtyManager::shutdown()` kills and removes every session. Dropping the manager does the same.
  - Tests: `c138_last_output_not_lost` (a program prints 1,000 lines and exits at once, and every line arrives), `c138_kill_ends_grandchildren` (Windows only: a program starts a child that sleeps, and after `kill` neither process is alive), `c138_exit_code`, `c138_ended_session_replays`, `c138_ended_cap_removes_oldest`, `c138_remove_forgets`, `c138_shutdown_kills_all`.
  - Tests never compare exact output bytes on Windows, because ConPTY redraws and adds its own control sequences. They search the output for marker text.

- **C-139: Privacy.**
  - Terminal bytes are never written to the event bus, event storage, or any log or trace at any level.
  - A session's buffer is freed when the session is removed, and when the manager shuts down.
  - **Events:** the manager publishes no events itself. Callers publish the task's state changes, as in feature 007.
  - Test `c139_no_bytes_in_logs` runs a session that prints a marker with a test log subscriber installed, and checks that the marker never appears in the captured logs.

### Diff in the core (T2)

- **C-140: Computing a diff.** `WorktreeManager::diff(worktree: &Path, base_sha: &str) -> Result<WorktreeDiff, WorktreeError>`.
  - **Which worktree:** `worktree` must be in this repository's own `list()`, inside the base folder, and not the main worktree. These are the same rules as C-35, and a path that fails them gives `NotManaged`.
  - **What it compares:** the working tree, including uncommitted and staged changes, against the merge base of `HEAD` and `base_sha`. `base_sha` must be 40 hex digits and must resolve with `git rev-parse --verify --end-of-options <sha>^{commit}`, or the error is `BadBaseRef`. A missing merge base gives a new `WorktreeError` variant, `NoMergeBase`.
  - **Safe git calls:**
    - **C-38 applies,** with its environment clearing, no shell and the absolute git path, with one exception: `current_dir` is the worktree, not `repo_root`.
    - **Extra hardening on every call:** `-c core.fsmonitor=false`, `-c core.quotepath=off`, `-c diff.external=`, and `GIT_OPTIONAL_LOCKS=0` in the environment, so the diff never takes the index lock while the agent uses git.
    - **Diff flags:** every diff call uses `--no-ext-diff --no-textconv --no-color --no-renames`.
    - **Output limit:** git's output is read with a limit. Once more than 2 MiB has been read for the text, or 1 MiB for a file list, git is killed and the result is marked truncated.
    - **Timeout:** each call is killed after 20 seconds, which gives `Timeout`.
  - **Exact layouts:**
    - `git … merge-base -- HEAD <sha>`;
    - `git … diff --no-ext-diff --no-textconv --no-color --no-renames -z --numstat <base> --`, to list changed files;
    - `git … diff --no-ext-diff --no-textconv --no-color --no-renames <base> --`, for the text;
    - `git … ls-files --others --exclude-standard -z`, for new files git does not track yet.
  - Tests:
    - `c140_working_tree_vs_merge_base`: committed, staged and unstaged changes all show;
    - `c140_untracked_listed`;
    - `c140_not_managed`: the main worktree and a folder outside the base;
    - `c140_bad_base` and `c140_no_merge_base`;
    - `c140_rejects_option_injection`: a base like `--output=x` gives `BadBaseRef` and creates no file;
    - `c140_env_is_cleared`: `GIT_DIR` pointing elsewhere is ignored;
    - `c140_fsmonitor_never_runs`: a repo config sets `core.fsmonitor` to a script that writes a file, and the file never appears;
    - `c140_external_diff_never_runs`: the same, with `diff.external` and a `textconv` driver in `.gitattributes`;
    - `c140_no_index_lock`: the diff works while a test holds `index.lock`.

- **C-141: The diff result.** `WorktreeDiff { base: String, files: Vec<DiffFile>, untracked: Vec<String>, text: String, truncated: bool }`.
  - `DiffFile { path: String, added: Option<u32>, removed: Option<u32>, binary: bool }`. Binary files (`-` in `--numstat`) have `binary: true` and no counts. Because renames are off, a renamed file shows as one deleted and one new path.
  - `text` holds at most 2 MiB. If git printed more, the text is cut at the last UTF-8 character boundary before the limit, and `truncated` is true. Bytes that are not valid UTF-8 are replaced with U+FFFD.
  - At most 2,000 files and 2,000 untracked paths are kept. The rest set `truncated`.
  - Paths come from the `-z` output, so names with spaces, quotes or new lines are exact.
  - Tests: `c141_binary_file`, `c141_rename_is_delete_and_add`, `c141_text_truncated_on_char_boundary`, `c141_file_cap`, `c141_odd_paths`.

### Claude Code command (T3)

- **C-142: Building the command.** The launcher of feature 007 (C-85) gains `ClaudeLauncher::build_command(task: &TaskRecord, options: &LaunchOptions) -> Result<LaunchCommand, LaunchError>`, with `LaunchCommand { program: PathBuf, args: Vec<OsString>, raw_args: Option<OsString>, cwd: PathBuf, env: Vec<(OsString, OsString)> }`. Its fields map one to one onto C-135's `PtySpec`.
  - It applies every C-84 and C-85 rule: the settings file, the duplicate-hooks check, the `UnsafeArgument` check, `COLMENA_TASK` and `COLMENA_PIPE`.
  - `program` is always absolute.
  - **`.cmd` shims:** when `claude` resolves to a `.cmd` or `.bat` file, `program` is `cmd.exe` from the system folder (found with `GetSystemDirectoryW`, never from `PATH`), `args` is empty, and `raw_args` is the outer-quoted form that `/s` expects. For example, with `C:\path with space\claude.cmd` and the arguments `--settings` and `C:\data\hooks.json`, `raw_args` is exactly:

    /d /s /c ""C:\path with space\claude.cmd" "--settings" "C:\data\hooks.json""

  That is: `/d /s /c`, a space, one opening quote, the quoted `.cmd` path, each argument quoted and preceded by one space, and one closing quote. The `UnsafeArgument` check guarantees that no argument contains a quote, `%`, `^`, `&`, `|`, `<` or `>`, so cmd cannot reinterpret it.
  - **`launch`** (C-85's console window) does not change. It keeps using the standard library's `Command`, whose own batch-file escaping it already relies on. `build_command` is only for terminals.
  - Tests: `c142_command_matches_launch` (the same program, logical arguments and environment as `c85_launch_args_and_env`), `c142_cmd_shim_wrapped`, `c142_unsafe_argument`, `c142_program_absolute`, and every existing `c84_*` and `c85_*` test still passes. The real `.cmd` run is covered by C-135 and C-148.
  - **Fake binary:** T3 extends `colmena-fake-claude` so that, when `FAKE_CLAUDE_INTERACTIVE=1` is set, it prints the marker `fake-claude ready`, then echoes each line it reads back as `echo: <line>`, until stdin closes.

### Presentational parts (T4)

These live in `@colmena/office`, with the same rules as feature 009: they take view-model props, never import the contracts or Tauri, and render agent text as plain text.

- **C-143: `TerminalView`.** It takes `{ subscribe(onChunk: (bytes: Uint8Array, replay: boolean) => void, onReset: () => void): () => void, write(data: string): void, onResize(cols: number, rows: number): void, exited?: { code: number | null } }`.
  - It uses `@xterm/xterm` with the fit addon only. No link addon, no web links, no clipboard addon, and `allowProposedApi: false`.
  - **Output:** each chunk goes through `terminal.write(bytes, callback)`. While more than 1 MiB is waiting for its callback, new chunks wait in a local queue. If the queue passes 8 MiB, the view drops it, clears the screen, unsubscribes and subscribes again, which gives a fresh replay.
  - **Replay input:** while a replay chunk is being written, and until its write callback runs, anything xterm emits through `onData` or `onBinary` is dropped. Otherwise xterm would answer old queries in the replay (for example a cursor position report) and send stray input to the program.
  - **Reset:** `onReset` clears the screen before a fresh replay arrives (after an overflow).
  - **Input:** key data goes to `write`. A paste longer than 16,000 UTF-16 code units is sent in pieces of at most 16,000 code units, in order. A piece never ends between the two halves of a surrogate pair.
  - **Size:** the fit addon measures the panel. The size is clamped to 20 to 500 columns and 5 to 200 rows. `onResize` is called once on mount and after each size change, debounced to 100 ms.
  - **Exit:** when `exited` is set, a line under the terminal says `Process exited with code <code>` (or `Process ended` with no code), and input is disabled.
  - The component is `data-testid="terminal-view"`.
  - Tests (with xterm mocked where jsdom cannot render): `c143_chunks_written_in_order`, `c143_flow_control_queue`, `c143_queue_cap_resubscribes`, `c143_replay_emits_no_input`, `c143_long_paste_split` (including a surrogate pair at the boundary), `c143_resize_clamped_and_debounced`, `c143_exit_line`, `c143_no_link_addon` (only `FitAddon` is loaded).

- **C-144: `ChatPanel`.** It takes `{ turns: ChatTurn[], busy: boolean, onSend(text: string): void, onCancel(): void, disabledReason?: string }`, with `ChatTurn { id: string, prompt: string, reply: string, ended?: string, truncated?: boolean }`.
  - Each turn shows the prompt, the reply as plain text (no Markdown, no HTML), and the end line when `ended` is set. A truncated turn adds `(part of the reply was dropped)`.
  - The prompt box takes 1 to 16,000 characters, counted as JavaScript string length. `Send` is disabled when the box is empty, when it is over the limit, or while `busy`. `Cancel` shows only while `busy`.
  - When `disabledReason` is set, the box is replaced by that text.
  - Permission requests do not appear here. They keep using feature 009's banner and `onOpenPermission` (C-151).
  - The component holds no turns of its own: they come from props, so switching tabs loses nothing.
  - The component is `data-testid="chat-panel"`, and each turn is `data-testid="chat-turn"`.
  - Tests: `c144_turns_plain_text`, `c144_send_rules`, `c144_cancel_only_when_busy`, `c144_disabled_reason`.

- **C-145: Diff view.**
  - **`parseUnifiedDiff(text: string): DiffFileView[]`** is a pure function. Each file has `{ path, hunks: { header, lines: { kind: "add" | "del" | "ctx" | "meta", text }[] }[] }`.
    - It reads `diff --git` headers, `---` and `+++` lines, `@@` lines and `Binary files … differ`. Unknown lines become `meta`. It never throws.
    - **`path`** is the `+++ b/<path>` path, or the `--- a/<path>` path when the new side is `/dev/null` (a deleted file). When neither line is present (a binary or mode-only change), it is the `b/` path from the `diff --git` header. A path that git quoted (`"b/…"`, with C escapes) is unquoted. With `core.quotepath=off` (C-140), only paths with control characters, quotes or backslashes are quoted.
    - It stops at 500 files and 20,000 lines in total, and then adds one `meta` line `Diff cut here`. This display cap is lower than the core's 2,000-file list (C-141). The file list in `DiffView` still shows every listed file.
  - **`DiffView`** takes `{ files: DiffFileSummary[], text: string, untracked: string[], truncated: boolean, loading?: boolean, error?: string, onRefresh(): void }`, where `DiffFileSummary` mirrors C-141's `DiffFile`.
    - A list of changed files with `+N −M` (or `binary`), then each file's hunks, then a section `New files` with the untracked paths.
    - Added and removed lines are marked by both colour and the leading `+` or `−`, so colour is not the only cue.
    - When `truncated` is true, a notice says `This diff is too large and was cut.`
    - States in this order: loading, then error, then `No changes yet.` when there are no files and no untracked paths.
  - The component is `data-testid="diff-view"`.
  - Tests: `c145_parse_basic`, `c145_parse_new_deleted_binary`, `c145_parse_quoted_path`, `c145_parse_caps`, `c145_parse_never_throws` (random input), `c145_view_states`, `c145_truncated_notice`.

- **C-146: Agent panel slots.** `AgentPanel` (feature 009, C-99) gains two optional props, `chat?: ReactNode` and `diff?: ReactNode`.
  - The tab order is Activity, Chat, Terminal, Diff. A tab shows only when its slot is given; Activity always shows.
  - The keyboard rules of C-99 apply to every tab that shows.
  - Tests: `c146_tab_order`, `c146_tabs_only_with_slots`, and the existing `c99_*` tests still pass.

### Terminals in the app (T5a)

- **C-147: Terminal commands.** The app holds one `PtyManager` in `AppState` and calls `shutdown` on exit. Each task has at most one agent session and one shell session.
  - **Commands:**
    - `term_open(repo, task, kind: "agent" | "shell", on_output: Channel<InvokeResponseBody>) -> Result<String, String>` returns the `PtyId` and subscribes the channel to that session.
      - **`agent`** only attaches. It needs a `claude-code` task whose session exists, running or ended. For an ACP task it gives `This agent has no terminal`. With no session it gives `Agent is not running`. Starting the agent is `task_start`'s job (C-148).
      - **`shell`** attaches to the task's shell, and starts it first if there is none or it has ended. The shell is `powershell.exe` from the system folder (`<system>\WindowsPowerShell\v1.0\powershell.exe`), with `-NoLogo`, in the task's worktree, at 120 by 30. It is never resolved from `PATH`.
      - **One subscription per session:** a new `term_open` on a session replaces the app's previous subscription to it, so remounting the tab never piles up subscriptions.
    - `term_write(id, data: String)` (up to 64 KiB as UTF-8) and `term_resize(id, cols, rows)`.
    - `term_close(id)`: for a shell, it kills and removes the session. For an agent session, it only drops the app's subscription; stopping the agent is `task_stop`'s job.
    - An id that the app did not create for an open repository gives `Unknown terminal`.
  - **The channel** sends raw bytes (`InvokeResponseBody::Raw`), never a JSON array of numbers. The webview receives an `ArrayBuffer`. Each message is one frame: a one-byte tag (`0` replay, `1` data, `2` exited, `3` overflow) followed by the payload (the bytes, or the exit code as a 4-byte little-endian signed integer, with `i32::MIN` for no code).
  - **Forwarding:** one thread per subscription drains the C-137 `Subscription` into the channel. If a send fails (the webview is gone), the thread drops the subscription and ends. When the receiver closes (the session was removed, C-138), the thread sends the `exited` frame if it has not already, and ends.
  - **Permissions:** each command gets its own permission file. The C-08 allow-list grows by exactly `allow-term-open`, `allow-term-write`, `allow-term-resize` and `allow-term-close`.
  - The TypeScript side decodes the frames in one small function with its own tests.
  - Tests in `src-tauri`: `c147_open_agent_attaches_only`, `c147_open_shell_starts_once`, `c147_agent_terminal_only_for_claude`, `c147_reopen_replaces_subscription`, `c147_close_shell_vs_agent`, `c147_unknown_terminal`, `c147_frame_encoding`, `c147_send_failure_drops_subscription`, the updated `c08_capabilities_minimal`. In the webview: `c147_decode_frames`.

- **C-148: Claude Code in a terminal.** Starting a `claude-code` task (C-87 `task_create` and `task_start`) spawns `build_command`'s command in a PTY of 120 columns by 30 rows, instead of a console window. `task_start` first removes the task's previous agent session, if any.
  - **Run state** (C-87) follows the PTY: `Running` while it runs, `Stopped` when it exits. A Claude Code session that exits within 10 seconds gives `Failed { reason: "Claude Code exited right after starting. Open its terminal to see why." }`. The ended session keeps its output (C-138), so the Terminal tab still shows it until the task is started again or removed.
  - **Stopping and removing:**
    - `task_stop` kills the agent session and keeps it as ended. The shell is left alone.
    - `task_remove`, `task_close_repo` and feature 013's `project_disconnect` kill and remove both the agent session and the shell before anything touches the worktree, because an open shell locks the folder on Windows.
  - **Fallback:** while the manual criterion C-153 has not passed, setting `COLMENA_CLAUDE_CONSOLE=1` uses C-85's console window, with C-87's original quick-exit message. The orchestrator removes this option in a follow-up once C-153 passes.
  - The task row (C-87) no longer says that Claude Code runs in its own window, except under the fallback.
  - Tests: `c148_claude_task_runs_in_pty` (with `colmena-fake-claude` in interactive mode), `c148_cmd_shim_runs` (Windows only: the fake copied as a `.cmd` wrapper in a folder with a space), `c148_quick_exit_failed_keeps_output`, `c148_stop_keeps_ended_session`, `c148_remove_kills_shell_too`, `c148_close_repo_kills_terminals`, `c148_console_fallback_env`.

- **C-149: The terminal tab.** The Agent panel passes a `terminal` slot (C-99) for every task.
  - For a `claude-code` task, it shows two buttons, `Claude Code` and `Shell`, and shows the agent terminal by default.
  - For an ACP task, it shows only `Shell`.
  - A shell opens only when the user presses `Shell`. It is never opened by itself.
  - When the channel reports overflow, the view resets and calls `term_open` again for a fresh replay.
  - **Restarts:** when the task's run state changes to `Running` again (after `task_start`), an open agent terminal resets and calls `term_open` again, so it attaches to the new session.
  - Tests (component tests with a mocked `invoke`): `c149_claude_task_default_agent`, `c149_acp_task_shell_only`, `c149_shell_only_on_click`, `c149_overflow_reopens`, `c149_restart_reattaches`.

### Chat and diff in the app (T5b)

- **C-150: Diff command.** `task_diff(repo, id) -> Result<TaskDiff, String>` calls C-140 with the task's worktree and its `TaskRecord.base_sha`, and returns C-141's fields. It runs off the main thread. Errors reach the webview as short strings and never include git's stderr.
  - The Agent panel's `diff` slot shows `DiffView`. It loads when the Diff tab is first opened and when the user presses `Refresh`. It never polls on its own.
  - Permission file `allow-task-diff`, added to the C-08 allow-list.
  - Tests: `c150_task_diff`, `c150_unknown_task`, and a component test `c150_diff_slot_loads_on_open`.

- **C-151: Chat and permissions in the Agent panel.** For a task with an ACP profile, the Agent panel's `chat` slot shows `ChatPanel`, fed by the task's 006 session (`acp_prompt`, `acp_cancel` and the `AcpOutput` channel).
  - **Turns** live in a store in the app, outside the component, keyed by task. Each task keeps at most 200 turns. They are lost when the app closes.
  - For a `claude-code` task there is no Chat tab. Claude Code is used through its terminal.
  - When the session has ended, `disabledReason` is the C-76 ended text.
  - **Permissions:** the C-76 permission dialog (`data-testid="acp-permission"`) keeps its content and rules. It now opens from feature 009's banner through `onOpenPermission`, instead of from the minimal panel.
  - Feature 006's minimal `acp-panel` (C-76) is removed from the shell. Its test `c76_panel_renders_output_and_permission` is replaced by `c151_chat_slot` and `c151_permission_dialog`, and the e2e test that used it is updated in T6.
  - Tests: `c151_chat_slot` (component test with a mocked `invoke` and channel), `c151_turns_survive_tab_switch`, `c151_permission_dialog`.

### End-to-end (T6)

- **C-152:** Test `c152_terminal_chat_diff`, with the e2e build (`e2e-fake-acp`, plus `colmena-fake-claude` in interactive mode):
  1. Create a `claude-code` task. The Terminal tab shows `fake-claude ready`. Typing a line shows `echo: <line>`.
  2. Open a shell, run `echo colmena-e2e`, and see the output.
  3. Change a file in the worktree from the shell. The Diff tab, after `Refresh`, lists that file.
  4. Create a `fake` ACP task, send a prompt from the Chat tab, and see the reply.
  5. Stop the Claude task. The terminal shows `Process exited`.
  - The test migrates any use of the old `acp-panel`.

### Manual check

- **C-153:** On Windows, with Claude Code installed and logged in:
  - a `claude-code` task runs Claude Code interactively in the Terminal tab, with colours, arrow keys and resizing working;
  - switching to another tab and back replays the screen in a usable state;
  - its hook events arrive in the office (feature 009);
  - closing Colmena ends that Claude Code session.

  The orchestrator adds this to `docs/specs/manual-criteria.md`. The T5a PR records the Claude Code version and the Windows build number used. C-153 replaces C-90.

## Out of scope

| Item | Where it goes |
| --- | --- |
| Keeping terminals alive across an app restart | Not planned. Sessions end with the app. |
| Several shells per task, tabs inside the terminal, split panes | Later |
| Other shells (cmd, Git Bash, pwsh 7) and a shell setting | Later. v1 uses only Windows PowerShell from the system folder. |
| Clickable links in the terminal | Not planned, for safety |
| Chat history saved to disk, Markdown rendering of replies | Later |
| Diffs against other refs, renames, staging or reverting from the diff view | Later |
| Blocking `filter.<name>.clean` programs during diff | Accepted gap, see "Trust model" |
| Terminal search and copy-on-select settings | Later |
| A newer `conpty.dll` shipped with the app | Decision 0005 keeps it open, if Windows 10 ConPTY proves too weak. |
