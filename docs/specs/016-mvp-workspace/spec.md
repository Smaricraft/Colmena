# Feature 016: MVP workspace (agents in in-app terminals)

- **Status:** T1 can start now. T2 waits for T1.
- **Stories:** US-03 and US-04, in part.
- **Decisions:** 0005 (ConPTY through `portable-pty`).
- **Why now:** On 2026-12-24 David asked for a minimum viable product that can be used today. The contracts (#22), the event bus (#28) and the worktree manager (#30) are still waiting for Grok Bot's security review. Features 007 and 009 T5 depend on them, so they cannot land today.

## Summary

This feature is a temporary **workspace** that works without the contracts and without the event bus.

- The user types a project folder.
- They start up to 16 running agents in it: Claude Code, Grok Build, OpenCode or a plain PowerShell.
- Each agent runs in a real terminal inside the app.
- A roster on the left shows every session and whether it is running or has ended.

It reuses two things that are already designed:
- the core terminal manager of feature 014 (T1, C-135 to C-139), unchanged;
- the merged `TerminalView` and `AgentRoster` components of `@colmena/office`.

The rules that matter most:
- **Fenced off.** All app code lives in one Rust module, `apps/desktop/src-tauri/src/workspace.rs`, and one folder, `apps/desktop/src/workspace/`. When 007 and 014 T5a land, their task commands replace this module. The channel frames are already the ones from C-147, so the frontend decoder and the `TerminalView` wiring carry over.
- **Fixed programs only.** The user picks a preset and never types a command or an argument.
- **Local only.** Terminal bytes are never logged, stored on disk or sent anywhere (C-139 applies).

Out of scope for this feature: worktrees, diff, hooks, the event bus, the timeline, chat and the 3D world. Those arrive in 004, 005, 007 and 014 T5. A follow-up (T3) adds an optional new worktree per agent once #30 merges.

## Acceptance criteria

- **C-174: Opening the workspace.**
  - The home screen gains a button under `Colmena v<version>`: `Open the workspace`. It sits next to feature 015's preview button, if that button is present.
  - The workspace has a header with:
    - a `Project folder` text field;
    - an `Open` button;
    - a `Back` button that returns to the home screen;
    - the note `Early version: agents run in terminals here. Tasks, worktrees and the live office come later.`
  - `workspace_open_folder(path)` checks the folder. It first trims whitespace and one pair of surrounding double quotes (Explorer's "Copy as path" adds them). The path must then be absolute, exist and be a directory. On success it returns the canonical path, with the Windows `\\?\` prefix removed (`\\?\UNC\server\share` becomes `\\server\share`). On failure it returns `Folder not found` or `Not a folder`.
  - The last folder that opened successfully is kept in `localStorage` under `colmena.workspace.folder`, and the field is prefilled with it.
  - Tests: `c174_workspace_button_opens`, `c174_back_returns_home`, `c174_folder_prefilled` (webview); `c174_open_folder_validation` (Rust: relative path, missing path, file, valid directory, a quoted path, and the `\\?\UNC\` case).

- **C-175: Presets and program lookup.**
  - The `New agent` menu offers four presets, with fixed ids and labels:

    | Id | Label | Program |
    | --- | --- | --- |
    | `claude` | Claude Code | `claude` |
    | `grok` | Grok Build | `grok` |
    | `opencode` | OpenCode | `opencode` |
    | `shell` | PowerShell | `powershell.exe` |

  - **PowerShell** comes from the system folder (`<system>\WindowsPowerShell\v1.0\powershell.exe`, with `<system>` from `GetSystemDirectoryW`, never from `%SystemRoot%` or `PATH`) with `-NoLogo`, as in C-147.
  - **The other presets** are resolved from `PATH`:
    - each `PATH` entry is tried in order;
    - each `PATHEXT` extension is tried in order, defaulting to `.COM;.EXE;.BAT;.CMD`;
    - only absolute `PATH` entries are used, and the current folder is never searched. Empty entries, quoted entries and entries containing `%` are skipped.
    - only candidates whose extension is `.exe`, `.com`, `.cmd` or `.bat` (case-insensitive) are accepted, whatever `PATHEXT` says, and a candidate must be a regular file.
  - **Starting the program:**
    - A `.exe` or `.com` starts directly, with no arguments.
    - A `.cmd` or `.bat` starts through C-135's `raw_args`, as in C-142: `program` is `cmd.exe` from `GetSystemDirectoryW`, `args` is empty, and `raw_args` is exactly `/d /s /c ""<full path>""` (the outer pair is the one `/s` strips). If the full path contains `"`, `%`, `^`, `&`, `|`, `<`, `>` or `!`, the preset gives `Unsafe program path` and nothing starts.
  - **Missing program:** when the program is not found, `workspace_start` gives `<Label> was not found on PATH. Install it, or start it from PowerShell.`
  - **The session:** the working folder is the opened folder, and the size is 120 by 30. The spec's `env` is only `COLMENA_WORKSPACE=1`; the core adds it to the inherited environment (C-135).
  - The lookup lives in `workspace.rs` and takes the `PATH`, `PATHEXT` and system folder as parameters, so tests never touch the real environment.
  - Tests: `c175_resolve_order` (the first `PATH` entry wins, `PATHEXT` order, relative, empty and `.` entries skipped, a directory named `claude.exe` skipped, `.VBS` in `PATHEXT` ignored), `c175_not_found_message`, `c175_cmd_shim_uses_cmd_exe` (checks the `raw_args` and program it builds), `c175_unsafe_program_path`, `c175_shell_from_system_folder`.

- **C-176: Commands.** The app holds one `PtyManager` in its state and calls `shutdown` when the app exits. Each command has its own permission file. The C-08 allow-list grows by exactly `allow-workspace-open-folder`, `allow-workspace-start`, `allow-workspace-list`, `allow-term-open`, `allow-term-write`, `allow-term-resize`, `allow-workspace-stop` and `allow-workspace-remove`.
  - **`workspace_start(folder, preset) -> Result<SessionInfo, String>`:**
    - It needs a folder that `workspace_open_folder` accepted earlier in this app run. Otherwise it gives `Open the folder first`.
    - It starts the session with C-175's rules.
    - A full core gives C-135's `TooManySessions` as `Too many running terminals (16). Stop one first.`
    - Any other start error gives `Could not start <Label>: <reason>`. The reason never includes terminal bytes.
    - The folder is compared, after the same canonicalisation, with the set of folders `workspace_open_folder` accepted.
  - **`workspace_list() -> Vec<SessionInfo>`:**
    - `SessionInfo { id, preset, label, folder, started_at_ms, state: "running" | "exited", exit_code: number | null }`.
    - `label` is fixed when the session starts: the preset label, plus ` 2`, ` 3` and so on, from a counter per preset and folder that never reuses a number.
    - `stopped_by_user: boolean` is true once `workspace_stop` ended the session.
    - The list follows the core: when C-138 drops the oldest ended session, it disappears from the list too.
    - The list is in start order.
  - **`term_open(id, on_output)`, `term_write` and `term_resize`:** the C-147 shapes, limits, channel and frame format (tags `0` replay, `1` data, `2` exited, `3` overflow), with one subscription per session. `term_open` takes a session id instead of `(repo, task, kind)`.
  - **`workspace_stop(id)`** kills the session and keeps it as ended (C-138).
  - **`workspace_remove(id)`** kills it if it is still running, and removes it.
  - An id this app run did not create gives `Unknown terminal`.
  - Tests in `src-tauri`, with test programs that the core tests already use, or new ones under `src-tauri/tests/`:
    - `c176_start_needs_open_folder`, `c176_start_and_list`, `c176_labels_numbered` (removing session 1 does not rename or reuse labels), `c176_too_many_sessions`, `c176_ended_cap_drops_oldest`, `c176_start_cmd_shim` (Windows only: a real `.cmd` in a folder whose path has a space);
    - `c176_stop_keeps_ended`, `c176_remove`, `c176_unknown_terminal`;
    - `c176_reopen_replaces_subscription`, `c176_frame_encoding`;
    - the updated `c08_capabilities_minimal`.

- **C-177: The workspace screen.**
  - Once a folder is open, the screen shows `AgentRoster` on the left and the selected session's `TerminalView` on the right.
  - **The roster** is built from `workspace_list`:
    - each session is one agent, named by its label;
    - a running session is `running` (the roster's active group);
    - an ended session with exit code `0`, or one with `stopped_by_user`, is `idle`;
    - any other ended session (including a null exit code) is `failed`.
    - The list refreshes every second while the screen is open, and right after every command.
  - **Starting a session:**
    - `New agent` opens a menu with the four presets.
    - Choosing one calls `workspace_start` and selects the new session.
    - An error shows in a `role="alert"` line under the header, as plain text.
  - **The selected session** has `Stop` (only while running) and `Remove` buttons above its terminal. For a running session, `Remove` is replaced in place by `Confirm remove` and `Cancel` (no `window.confirm`). Removing the selected session clears the terminal area.
  - `TerminalView` is keyed by session id.
  - **Empty states:** with no folder open, the screen shows `Open a project folder to start agents.`; with a folder and no sessions, `No agents yet. Use New agent.`
  - **Ended sessions:** an ended session keeps its terminal output on screen, and `TerminalView` gets `exited` with the code.
  - **Overflow:** when the channel reports overflow, the view resets and calls `term_open` again, as in C-149.
  - **Shared code:** the frame decoder is one small function, `decodeFrame`, with its own tests. It sits in `apps/desktop/src/workspace/frames.ts` so that 014 T5a can move it.
  - Tests (component tests with a mocked `invoke` and `Channel`):
    - `c177_roster_from_list`, `c177_status_mapping`;
    - `c177_new_agent_selects`, `c177_error_alert`;
    - `c177_stop_and_remove`, `c177_remove_confirms_running`, `c177_remove_selected_clears_view`, `c177_polls_every_second` (fake timers), `c177_empty_states`;
    - `c177_overflow_reopens`, `c177_decode_frames`.

- **C-178: Exit and cleanup.**
  - When the main window closes, the app calls `PtyManager::shutdown`, so no agent process outlives the app. On Windows, C-135's Job Object also covers a crash.
  - The workspace never writes to the project folder by itself.
  - Tests: `c178_shutdown_on_exit` (the app's exit hook calls `shutdown`; checked through a test seam in `workspace.rs`).

- **C-179: Manual check on Windows (manual).**
  - From `pnpm --filter @colmena/desktop tauri dev`, open a real repository folder.
  - Start `PowerShell`, then `Claude Code` (if installed), then a second `PowerShell`.
  - In each terminal, type a command and see its output. Resize the window.
  - Stop one session and remove another.
  - Close the app, then check in Task Manager that no `claude`, `node`, `cmd` or `powershell` process from the app remains.
  - The person who runs it writes the result in the PR. It is added to `docs/specs/manual-criteria.md`.

## Relation to other features

- 014 T1 (C-135 to C-139) is built as written, as this feature's T1.
- 014 T5a replaces `workspace.rs` and `src/workspace/` with task-based terminals. When it lands, it removes the workspace button, and deletes or adapts these tests. This feature changes no 014 criterion.
- Feature 015's preview stays as it is. The home screen shows both buttons.
