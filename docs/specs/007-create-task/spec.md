# Feature 007: Create a task: worktree plus agent

- **Status:**
  - T1 is ready once features 002 (contracts) and 004 (worktrees) are merged.
  - T2 also needs feature 005 T2, the `colmena-hook` binary, and feature 006 T3, the process helpers.
  - T3 also needs T1, T2 and feature 006 T4.
- **Stories:** US-03
- **Decisions:** none new. This spec amends feature 005 (C-46 gains `task` from `COLMENA_TASK`) and feature 006 (C-71 gains `task`, and C-73 exposes its process helpers).

## Summary

A task is one unit of work: one title, one slug, one worktree on one branch, and one agent working in it. Creating a task:
1. makes its worktree with feature 004's `WorktreeManager`;
2. records the task;
3. starts the agent the user chose, inside the worktree.

From then on, every event the agent produces carries the task id, so the UI can group what each agent does by task.

In v1, the agents are:
- the two ACP profiles of feature 006, Grok Build and OpenCode, which run inside Colmena;
- Claude Code, which runs in its own console window with Colmena's hooks loaded. The console window is a **temporary measure**: feature 009 replaces it with a terminal panel inside the app, over a ConPTY in the core.

The rules that matter most:
- a task's slug is never reused in a repository, so stored history never mixes two tasks;
- Colmena never edits the user's own Claude Code settings. It passes its hooks with `--settings` instead, which keeps the project connection reversible (feature 013);
- whether an agent is running is never persisted, because after a restart that state could be false. It is worked out from the live processes.

## Trust model

- **The repository and its worktrees:** the user's own, as in feature 004.
- **From the webview:** the title, the repository path, the profile id and the base ref are untrusted input. Each one is checked here or in feature 004.
- **The task file:** it is in the user's local app data, and is read as untrusted, because it could be damaged or edited by hand.

## Acceptance criteria

Criterion ids continue from feature 006. Every criterion needs a test whose name or doc comment contains its id. Tests use a temporary git repository and a temporary app-data folder that the test creates itself.

### Task registry in the core (T1)

- **C-79: Model and store.** `colmena_core::tasks::TaskRegistry::open(manager: WorktreeManager, data_dir: Option<PathBuf>)` keeps the tasks of one repository.
  - **Record:** `TaskRecord { id: TaskId, title: String, slug: String, profile: String, worktree: PathBuf, branch: String, base_sha: String, created: Timestamp, lifecycle: Lifecycle }`.
    - `Lifecycle` is `Active` or `Removed { at: Timestamp }`.
    - `id` is the slug, as a `TaskId`.
    - `profile` is a profile id from C-86, kept as text.
  - **Title:** 1 to 120 characters, with control characters and Unicode format characters (Cf) removed, and trimmed. A title that is empty after that gives `InvalidTitle`.
  - **The file:**
    - It is `<data_dir>/tasks/<repo-key>.json`, where `<repo-key>` is C-33's key. Without `data_dir`, the folder is `%LOCALAPPDATA%\colmena` on Windows and `~/.colmena` elsewhere.
    - Its shape is `{ "v": 1, "repo": "<canonical repo root>", "tasks": [ … ] }`.
    - It is written atomically: to a temporary file in the same folder, then renamed over the old one.
    - It is at most 1 MiB. A write that would pass that gives `StoreFull`.
  - **Reading the file:**
    - A file that is missing means an empty list.
    - A file that is over 1 MiB, is not valid JSON, has a different `v` or `repo`, or holds a record that does not validate is renamed to `<name>.corrupt-<UTC yyyymmddThhmmss>`. The registry then starts empty, and `open` reports `recovered_from: Some(path)`.
  - **Not stored:** whether an agent is running is never written to the file (C-87).
  - Tests:
    - `c79_round_trip`;
    - `c79_atomic_write`, where a crash simulated between the write and the rename leaves the old file intact;
    - `c79_corrupt_file_backed_up`, covering bad JSON, a wrong `v`, a wrong `repo`, a bad record and a file over 1 MiB;
    - `c79_title_rules`;
    - `c79_store_full`.

- **C-80: Create.** `create(NewTask { title, profile, agent: AgentKind, base_ref }) -> Result<TaskRecord, TaskError>`:
  - **Slug from the title:**
    - lowercase it;
    - change every run of characters outside `[a-z0-9]` into one `-`;
    - trim `-` from both ends;
    - cut it to 36 characters, then trim `-` again;
    - if it is empty or a C-36 reserved name, use `task`.
  - **Never reused:** if the slug is taken by any record, `Active` or `Removed`, or by an existing folder or branch (C-36 `AlreadyExists` or `BranchExists`), the next free one of `-2` to `-99` is added. If none is free, the error is `SlugExhausted`. The 36-character cut leaves room for the suffix inside C-36's 40.
  - **Steps:** it calls `WorktreeManager::create` with the agent and the slug, then saves the record with `base_sha` set to the resolved commit.
  - **Failed save:** if saving fails, the new worktree is removed again, using `remove` with `force: false` and `delete_branch: true`, and the save error is returned.
  - **Errors** from feature 004 pass through inside `TaskError::Worktree(WorktreeError)`.
  - Tests:
    - `c80_create_makes_worktree_and_record`;
    - `c80_slug_rules`, covering accents, symbols, a reserved name, an empty title after cleaning and a long title;
    - `c80_slug_never_reused`, which covers a `Removed` record, an existing branch and an existing folder;
    - `c80_slug_exhausted`;
    - `c80_save_failure_rolls_back`.

- **C-81: Remove.** `remove(id, RemoveTask { force, delete_branch })`:
  - **Steps:** it calls `WorktreeManager::remove` on the task's worktree with the same flags, then marks the record `Removed`. The record stays as a tombstone, so the slug is never reused.
  - **Already gone:** if the worktree no longer exists, the record is marked `Removed` with no git call.
  - **Errors:**
    - `Dirty`, `Locked` and the other feature 004 errors leave the record `Active`, and are returned;
    - `BranchNotMerged` comes after the worktree is already gone, so the record is marked `Removed` and the error is still returned;
    - an unknown or already `Removed` id gives `UnknownTask`.
  - **The caller** stops the task's agent before calling `remove`, as C-88 does. The registry itself starts and stops no processes.
  - Tests:
    - `c81_remove_marks_tombstone`;
    - `c81_dirty_keeps_active`;
    - `c81_missing_worktree`;
    - `c81_branch_not_merged_still_removed`;
    - `c81_unknown_task`.

- **C-82: Reconcile and adopt.** `open` and `refresh()` compare the records with `WorktreeManager::list()`.
  - An `Active` record whose worktree no longer exists is marked `Removed`.
  - A managed worktree that has no `Active` record is listed in `orphans()` as `Orphan { path, branch }`.
  - **Adopting:** `adopt(path, title, profile)` turns an orphan into an `Active` record.
    - The slug is the worktree folder name, which already follows C-36.
    - `base_sha` is the worktree's current `HEAD`.
    - The agent is the one implied by the branch prefix of C-33. If the slug already belongs to a record, the error is `SlugTaken`.
  - Tests:
    - `c82_reconcile_marks_missing_removed`;
    - `c82_orphans_listed`;
    - `c82_adopt`;
    - `c82_adopt_slug_taken`.

- **C-83: Events, locking and errors.**
  - **Events:** after each change that succeeds, the registry publishes one event on the `EventBus`:

    | Change | `kind` | `activity` | `text` |
    | --- | --- | --- | --- |
    | create | `note` | `idle` | `Task created` |
    | adopt | `note` | `idle` | `Task adopted` |
    | remove | `note` | `idle` | `Task removed` |
    | a record marked `Removed` by reconcile | `note` | `idle` | `Task worktree missing` |

    Every one has `source: core`, `task` set to the task id, `worktree` and `branch` set from the record, and the agent `{ id: "colmena:core", kind: other, name: "Colmena" }`. The title is never in an event.
  - **Locking:** all calls on one repository are serialised with one lock, the same way as C-39. The file is written only while the lock is held.
  - **Errors:** every call returns a `TaskError`, never a panic. The variants are `InvalidTitle`, `SlugExhausted`, `SlugTaken`, `UnknownTask`, `StoreFull`, `Io`, `Corrupt` and `Worktree(WorktreeError)`.
  - Tests:
    - `c83_events_published`;
    - `c83_parallel_creates`, with 8 parallel creates that all get distinct slugs from the same title;
    - `c83_errors_are_typed`.

### Claude Code launcher (T2)

- **C-84: Settings file.** A new crate, `colmena-claude-launcher` in `adapters/claude-hooks/launcher/`, depends on `colmena-contracts` and on `colmena-acp` for the process helpers of C-73. The crate of C-46 keeps its own dependency list.
  - **Writing the file:** `write_settings(data_dir, hook_path) -> Result<PathBuf, LaunchError>` writes `<data_dir>/claude/colmena-hooks.json`. Its content is exactly the hooks block of C-50, made by the same code, which T2 moves into a small shared module of the hook crate.
    - The file is rewritten on each launch, so it always points to the current `colmena-hook`.
    - `hook_path` is `colmena-hook.exe` (`colmena-hook` on other systems) in the same folder as the running app executable. If it is not there, the error is `HookNotFound`.
  - **Duplicates:** `hooks_already_configured(worktree) -> bool` checks whether a `colmena-hook` command is already configured, so the hooks do not run twice. It reads, if present:
    - `~/.claude/settings.json`;
    - `<worktree>/.claude/settings.json`;
    - `<worktree>/.claude/settings.local.json`.

    It returns true when any hook `command` in them contains `colmena-hook`. Files over 1 MiB, or that are not valid JSON, count as not configured.
  - Tests:
    - `c84_settings_match_print_settings`;
    - `c84_hook_not_found`;
    - `c84_detects_existing_hooks`, covering each of the three files, bad JSON and a large file.

- **C-85: Launch and stop.** `ClaudeLauncher::launch(task: &TaskRecord, options) -> Result<ClaudeProcess, LaunchError>`:
  - **Finding Claude Code:** the program `claude` is found with `colmena_acp::process::resolve_program`, so the C-73 rules apply. If it is missing, the error is `AgentNotInstalled { program: "claude" }`.
  - **Arguments:** `--settings <file>` when `hooks_already_configured` is false. When it is true, there are no arguments, and `ClaudeProcess::own_hooks` is true.
  - **Process:**
    - the working directory is the task's worktree;
    - the environment is inherited, plus `COLMENA_TASK=<task id>`, plus `COLMENA_PIPE` when the app's IPC server uses a pipe name that is not the default;
    - on Windows, the process is created with `CREATE_NEW_CONSOLE`, so Claude Code gets its own window. stdin, stdout and stderr are not piped.
  - **Stopping:**
    - `ClaudeProcess::stop()` uses `colmena_acp::process::kill_tree`;
    - `ClaudeProcess::wait_exit()` resolves when the process exits, including when the user closes the console window.
  - **Other systems:** it starts `claude` in the background with the same arguments and environment, with no new window. This is for tests only, because v1 targets Windows.
  - Tests:
    - `c85_launch_args_and_env`, which uses a stand-in `claude` script that records its arguments, environment and working directory;
    - `c85_own_hooks_skips_settings`;
    - `c85_not_installed`;
    - `c85_stop_and_exit_are_seen`.

### App (T3)

- **C-86: Profiles.** A task's agent is one of the 006 profiles, plus `claude-code`. Only the 006 profiles go through `AcpManager`.

  | Profile id | Runs through | `AgentKind` for the branch |
  | --- | --- | --- |
  | `claude-code` | C-85 launcher | `claude_code` |
  | `grok-build` | `AcpManager` (C-73) | `grok_build` |
  | `opencode` | `AcpManager` | `opencode` |
  | `fake`, only where C-73 allows it | `AcpManager` | `other` |

  - Cursor, Copilot, Antigravity and other agents are out of scope in v1.
  - Test `c86_profile_table` in `src-tauri` checks each row, and that an unknown profile id is rejected.

- **C-87: Commands and run state.** The app holds one `TaskRegistry` per open repository, and a run-state map in memory only.
  - **Run state:** `Running`, `Stopped`, or `Failed { reason }`, worked out from the live `AcpSession` or `ClaudeProcess`. When the process exits, the state becomes `Stopped`. That includes a closed console window.
  - **Commands:**
    - `task_open_repo(path) -> Result<RepoView, String>` opens the registry. A path that is not a repository's main top level gives C-33's `NotARepo` message. `RepoView` holds the tasks, the orphans and `recovered_from`;
    - `task_list(repo) -> RepoView`, where each task also gets its run state;
    - `task_create(repo, title, profile, base_ref) -> Result<TaskView, String>`. It creates the task, then starts its agent:
      - an ACP profile goes through `AcpManager` with the task id. The returned `TaskView` carries the 006 session id, so the panel can show the session's output;
      - `claude-code` goes through the C-85 launcher.
      - If starting fails, the task is kept with run state `Failed`, and can be started again;
    - `task_start(repo, id)` and `task_stop(repo, id)`;
    - `task_remove(repo, id, force, delete_branch)`, which first stops the agent;
    - `task_adopt(repo, path, title, profile)`.
  - **Base ref:** empty means `HEAD`. Otherwise the text is passed to C-38's checks.
  - **Limits:**
    - at most 4 open repositories;
    - one running agent per task;
    - the 8-session cap of C-73 applies to the ACP tasks.
  - **Permissions:** each command gets its own permission file. The C-08 allow-list grows by exactly `allow-task-open-repo`, `allow-task-list`, `allow-task-create`, `allow-task-start`, `allow-task-stop`, `allow-task-remove` and `allow-task-adopt`.
  - **On exit:** the app stops every running agent.
  - Tests in `src-tauri`:
    - `c87_create_starts_fake_agent`, with the `e2e-fake-acp` feature;
    - `c87_failed_start_keeps_task`;
    - `c87_remove_stops_agent_first`;
    - `c87_run_state_not_persisted`;
    - the updated `c08_capabilities_minimal`.

- **C-88: Tasks panel (minimal).** The shell gets a panel, `data-testid="tasks-panel"`.
  - **Opening a repository:** a repository field and an `Open` button. If `recovered_from` is set, a notice says that the task file was damaged and backed up.
  - **Creating a task:** a title field, a profile picker (C-86, with not-installed profiles disabled), a base ref field whose placeholder is `HEAD`, and a `Create task` button.
  - **The task list:** one row per `Active` task, `data-testid="task-row"` with `data-task-id`. Each row shows:
    - the title, the branch and the profile;
    - the run state;
    - the buttons `Start` or `Stop`, plus `Remove`.

    For an ACP task, the row also has `Open session`, which selects the session in the 006 panel.
  - **Removing:** a confirmation dialog with `force` and `delete_branch` checkboxes, both off by default. It shows feature 004 errors such as `Dirty` in plain words.
  - **Claude Code tasks:** the row says that Claude Code runs in its own window. When `own_hooks` is true, it adds `using your own hook settings`.
  - **Orphans:** a section listing them, each with `Adopt` and `Remove`.
  - Test: a component test, `c88_tasks_panel`, next to the source, with a mocked `invoke`.

### End-to-end (T4)

- **C-89:** Test `c89_task_with_fake_agent`. It uses the same fake-agent setup as C-77, with a temporary repository that has one commit.
  1. It opens the repository in `tasks-panel`, then creates a task titled `E2E task` with the `fake` profile.
  2. A `task-row` with `data-task-id="e2e-task"` appears, and the run state is `Running`.
  3. Within 5 seconds, a `bus-row` with `data-agent-id="colmena:core"` is visible, and so is a `bus-row` whose `data-agent-id` starts with `fake:`.
  4. The worktree folder exists on disk.
  5. The test stops the task, then removes it with `delete_branch` checked. The row disappears, and the folder is gone.

### Manual check

- **C-90:** On Windows, with Claude Code installed and logged in:
  - creating a `claude-code` task opens a console window with Claude Code in the task's worktree;
  - its hook events appear in the bus with that task id;
  - closing the window turns the run state to `Stopped`.

  This is a manual criterion. The orchestrator adds it to `docs/specs/manual-criteria.md`, and the T3 PR records the Claude Code version used. It also checks that a user who already has `colmena-hook` in their own settings does not get each event twice.

## Out of scope

- An embedded terminal for Claude Code, which comes in feature 009 with a ConPTY in the core.
- Choosing a project from a list, and connecting or disconnecting a project, which is feature 013.
- Creating a task from a spec task row, which comes with feature 011 T5. `TaskRecord` can gain a `spec_task` field then.
- Cursor, Copilot, Antigravity and other agents.
- Moving a task to another agent, or a fallback inside a task.
- Containers, which come in v2.
- Killing agents that survive an app crash. See the known gap in feature 006's plan.
