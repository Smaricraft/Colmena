# Feature 007: Create a task: worktree plus agent

- **Status:**
  - T1 is ready once features 002 (contracts), 003 T1 (event bus) and 004 (worktrees) are merged.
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
- Claude Code, which runs in its own console window with Colmena's hooks loaded. The console window is a **temporary measure**: feature 014 (C-148) replaces it with a terminal panel inside the app, over a ConPTY in the core, and C-153 replaces the manual criterion C-90.

The rules that matter most:
- a task's slug is never reused in a repository, so stored history never mixes two tasks;
- Colmena never edits the user's own Claude Code settings. It passes its hooks with `--settings` instead, which keeps the project connection reversible (feature 013);
- whether an agent is running is never persisted, because after a restart that state could be false. It is worked out from the live processes.

## Trust model

- **The repository and its worktrees:** the user's own, as in feature 004.
- **From the webview:** the title, the repository path, the profile id and the base ref are untrusted input. Each one is checked here or in feature 004.
- **The task file:** it is in the user's local app data, and is read as untrusted, because it could be damaged or edited by hand. Every record is checked (C-79) before its paths are used as a working directory or a `remove` target.
- **Repository content:** a repository's own `.claude/` settings can mention `colmena-hook`. Colmena then skips adding its hooks for that task (C-84). That is accepted, and the task row shows it.
- **Titles:** the title stays in the task file and the UI. The slug, which is derived from the title, is the only title-based value that leaves the file. It does so as `task`, in `branch` and in `worktree`.

## Acceptance criteria

Criterion ids continue from feature 006. Every criterion needs a test whose name or doc comment contains its id. Tests use a temporary git repository and a temporary app-data folder that the test creates itself.

### Task registry in the core (T1)

- **C-79: Model and store.** `colmena_core::tasks::TaskRegistry::open(manager: WorktreeManager, bus: EventBus, data_dir: Option<PathBuf>) -> Result<(TaskRegistry, OpenReport), TaskError>` keeps the tasks of one repository.
  - **Feature 004 API:** T1 adds the read-only accessors `repo_root()`, `base_dir()` and `repo_key()` to `WorktreeManager`, because the registry needs them.
  - **`OpenReport`:** `{ recovered_from: Option<PathBuf>, read_only: bool }`.
  - **Record:** `TaskRecord { id: TaskId, title: String, slug: String, profile: String, worktree: PathBuf, branch: String, base_sha: String, created: Timestamp, lifecycle: Lifecycle }`.
    - `Lifecycle` is `Active` or `Removed { at: Timestamp }`.
    - `id` is the slug, as a `TaskId`.
    - `profile` is a profile id from C-86, kept as text.
  - **Title:** control characters and Unicode format characters (Cf) are removed, and then the title is trimmed. What remains must be 1 to 120 characters, counted as Unicode scalar values. Otherwise the error is `InvalidTitle`.
  - **The file:**
    - It is `<data_dir>/tasks/<repo-key>.json`, where `<repo-key>` is C-33's key. Without `data_dir`, the folder is `%LOCALAPPDATA%\colmena` on Windows and `~/.colmena` elsewhere.
    - Its shape is `{ "v": 1, "repo": "<canonical repo root>", "tasks": [ … ] }`.
    - It is written atomically: to a temporary file in the same folder, then renamed over the old one.
    - It is at most 1 MiB and 5,000 records. A write that would pass either limit gives `StoreFull`.
  - **Checking a record:**
    - `id` equals `slug`, and the slug passes C-36;
    - `branch` is `<prefix>/<slug>`, with a C-33 prefix;
    - `worktree` is exactly `<base>/<slug>` for this manager's base, compared as C-35 does;
    - `base_sha` is 40 lowercase hex digits;
    - `profile` is 1 to 32 characters of `[a-z0-9-]`;
    - the title passes the title rule;
    - no two records share a slug.

    The app checks `profile` again against the C-86 table before it starts an agent.
  - **Reading the file:**
    - A file that is missing means an empty list.
    - The file is read with a cap of 1 MiB plus one byte, so an oversized file is detected without reading it all.
    - **A newer `v`** (greater than 1) is not touched. The registry opens read-only (`read_only: true`), and every change fails with `ReadOnly`. This keeps the tombstones, and so the never-reuse rule, safe from an older Colmena.
    - **A damaged file** is one that is over 1 MiB, is not valid JSON, has `v` 0 or missing, has a different `repo`, or holds a record that fails the checks. It is renamed to `<name>.corrupt-<UTC yyyymmddThhmmss>`, with `-2`, `-3`… added if that name exists. Only the 5 newest backups of each file are kept. The registry then starts empty, and `recovered_from` is the backup's path.
    - Slugs are still never reused after a recovery, because C-80 also checks the existing folders and branches.
  - **Not stored:** whether an agent is running is never written to the file (C-87).
  - Tests:
    - `c79_round_trip`;
    - `c79_atomic_write`, where a test-only failpoint (`cfg(test)`) that fails before the rename leaves the old file intact;
    - `c79_corrupt_file_backed_up`, covering bad JSON, `v` 0, a wrong `repo`, each record check, a file over 1 MiB, a backup name that already exists, and the limit of 5 backups;
    - `c79_newer_version_read_only`;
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
  - **Failed save:** if saving fails, the new worktree is removed again, using `remove` with `force: true` and `delete_branch: true`, because a trusted `post-checkout` hook may already have changed files in it. The save error is returned.
  - **Errors** from feature 004 pass through inside `TaskError::Worktree(WorktreeError)`.
  - Tests:
    - `c80_create_makes_worktree_and_record`;
    - `c80_slug_rules`, covering accents, symbols, a reserved name, an empty title after cleaning and a long title;
    - `c80_slug_never_reused`, which covers a `Removed` record, an existing branch and an existing folder;
    - `c80_slug_exhausted`;
    - `c80_save_failure_rolls_back`.

- **C-81: Remove.** `remove(id, RemoveTask { force, delete_branch })`:
  - **Steps:** it calls `WorktreeManager::remove` on the task's worktree with the same flags, then marks the record `Removed`. The record stays as a tombstone, so the slug is never reused.
  - **Already gone:** a worktree is gone when its path is not in `WorktreeManager::list()`, or is listed as `prunable`. In that case the record is marked `Removed` with no git call. Pruning is left to git.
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
  - An `Active` record whose worktree is gone, in the sense of C-81, is marked `Removed`.
  - A managed, non-prunable worktree that has no `Active` record is listed in `orphans()` as `Orphan { path, branch, adoptable }`. `adoptable` is false when its slug belongs to a `Removed` record, or its branch does not have a C-33 prefix.
  - **Adopting:** `adopt(path, title, profile, agent: AgentKind)` turns an orphan into an `Active` record.
    - The path must be in `orphans()` and adoptable, or the error is `NotOrphan`.
    - `agent` must give the orphan's branch prefix through C-33, or the error is `ProfileMismatch`.
    - The slug is the worktree folder name, which already follows C-36.
    - `base_sha` is the worktree's current `HEAD`.
    - If the slug already belongs to a record, the error is `SlugTaken`.
  - Tests:
    - `c82_reconcile_marks_missing_removed`;
    - `c82_orphans_listed`;
    - `c82_adopt`;
    - `c82_adopt_rules`, covering a path that is not an orphan, a tombstoned slug, and the wrong agent;
    - `c82_prunable_not_orphan`.

- **C-83: Events, locking and errors.**
  - **Events:** after each change that succeeds, the registry publishes one event on the `EventBus`:

    | Change | `kind` | `activity` | `text` |
    | --- | --- | --- | --- |
    | create | `note` | `idle` | `Task created` |
    | adopt | `note` | `idle` | `Task adopted` |
    | remove | `note` | `idle` | `Task removed` |
    | a record marked `Removed` by reconcile | `note` | `idle` | `Task worktree missing` |

    Every one has:
    - `source: core`;
    - `task` set to the task id;
    - `worktree` and `branch` from the record, each omitted when it is over 255 characters or is not valid UTF-8;
    - the agent `{ id: "colmena:core", kind: other, name: "Colmena" }`.

    The title is never in an event.
  - **Locking:** all calls on one repository are serialised with one lock, the same way as C-39. The file is written only while the lock is held.
  - **Errors:** every call returns a `TaskError`, never a panic. The variants are `InvalidTitle`, `InvalidPath`, `SlugExhausted`, `SlugTaken`, `NotOrphan`, `ProfileMismatch`, `UnknownTask`, `StoreFull`, `ReadOnly`, `Io` and `Worktree(WorktreeError)`. Feature 013 adds `HasActiveTasks { ids }` for `forget` (C-129), whose "Project disconnected" event has no `task`, `worktree` or `branch`. A new worktree path that is not valid UTF-8 gives `InvalidPath`, and the worktree is rolled back as in C-80.
  - Tests:
    - `c83_events_published`;
    - `c83_title_never_in_events`, with the title `Secret Title 123!`, which must not appear in any serialized event;
    - `c83_parallel_creates`, with 8 parallel creates that all get distinct slugs from the same title;
    - `c83_errors_are_typed`.

### Claude Code launcher (T2)

- **C-84: Settings file.** A new crate, `colmena-claude-launcher`, lives in `adapters/claude-hooks/launcher/`.
  - **Dependencies:**
    - `colmena-contracts`;
    - `colmena-claude-hooks`, which gains a library target with a `settings` module holding the C-50 block, so `print-settings` and the launcher share one copy;
    - `colmena-acp`, for the process helpers of C-73. That pulls tokio into the launcher, which is accepted, because only the app links the launcher and the app already uses tokio.
  - **The hook binary:** its own dependency list (C-46) does not change.
  - **Writing the file:** `write_settings(data_dir, hook_path) -> Result<PathBuf, LaunchError>` writes `<data_dir>/claude/colmena-hooks.json`. Its content is exactly the hooks block of C-50, made by the same code, which T2 moves into a small shared module of the hook crate.
    - The file is rewritten on each launch, so it always points to the current `colmena-hook`. The write is atomic, as in C-79, because other Claude Code windows may be reading the file.
    - By default, `hook_path` is `colmena-hook.exe` (`colmena-hook` on other systems) in the same folder as the running app executable. If the file does not exist, the error is `HookNotFound`.
  - **Duplicates:** `hooks_already_configured(worktree) -> bool` checks whether a `colmena-hook` command is already configured, so the hooks do not run twice. It reads, if present:
    - `<config>/settings.json`, where `<config>` is `CLAUDE_CONFIG_DIR` when it is set, and `~/.claude` otherwise;
    - `<worktree>/.claude/settings.json`;
    - `<worktree>/.claude/settings.local.json`.

    It returns true when any string at `hooks.<event>[].hooks[].command` contains `colmena-hook`. Text anywhere else in a file does not count. Each file is read with a cap of 1 MiB plus one byte. A larger file, or one that is not valid JSON, counts as not configured.
  - Tests:
    - `c84_settings_match_print_settings`;
    - `c84_hook_not_found`;
    - `c84_detects_existing_hooks`, covering each of the three files, `CLAUDE_CONFIG_DIR`, a mention outside `command`, bad JSON and a large file;
    - `c84_atomic_settings_write`.

- **C-85: Launch and stop.** `ClaudeLauncher::launch(task: &TaskRecord, options: LaunchOptions) -> Result<ClaudeProcess, LaunchError>`.
  - **Note:** feature 014 runs Claude Code in an in-app terminal instead (C-142, C-148). This console path stays only as the `COLMENA_CLAUDE_CONSOLE=1` fallback until C-153 passes.
  - **`LaunchOptions`:** `{ data_dir: PathBuf, hook_path: Option<PathBuf>, pipe: Option<String>, search_path: Option<OsString> }`.
    - `search_path` replaces `PATH` for the lookup. It exists so tests never change the process environment. The app always passes `None`.
  - **Finding Claude Code:** the program `claude` is found with `colmena_acp::process::resolve_program(name, search_path)`, so the C-73 rules apply. If it is missing, the error is `AgentNotInstalled { program: "claude" }`.
  - **Arguments:** `--settings <file>` when `hooks_already_configured` is false. When it is true, there are no arguments, and `ClaudeProcess::own_hooks` is true.
    - The settings path is Colmena's own app-data path, not user input. It must still contain only letters, digits, spaces and `:\/._-`, or the error is `UnsafeArgument`. That keeps it safe when `claude` resolves to a `.cmd` file.
  - **Process:**
    - the working directory is the task's worktree;
    - the environment is inherited, plus `COLMENA_TASK=<task id>`, plus `COLMENA_PIPE` when the app's IPC server uses a pipe name that is not the default;
    - on Windows, the process is created with `CREATE_NEW_CONSOLE`, so Claude Code gets its own window. stdin, stdout and stderr are not piped.
  - **Stopping:**
    - `ClaudeProcess::stop()` uses `colmena_acp::process::kill_tree`;
    - `ClaudeProcess::wait_exit()` resolves with the exit code when the process exits, including when the user closes the console window.
  - **Other systems:** it starts `claude` in the background with the same arguments and environment, with no new window. This is for tests only, because v1 targets Windows.
  - Tests:
    - `c85_launch_args_and_env`. It uses a test-only binary, `colmena-fake-claude`, built under the crate feature `test-bins`. The test copies it as `claude.exe` into a temporary folder that it passes as `search_path`. The binary writes its arguments, its working directory, `COLMENA_TASK` and `COLMENA_PIPE` as JSON to the file named in `FAKE_CLAUDE_OUT`;
    - `c85_unsafe_settings_path`;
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
  - **Note:** with feature 014, a `claude-code` task's run state follows its terminal session, and the quick-exit message changes (C-148). The text below stays for the console fallback.
  - **Run state:** `Running`, `Stopped`, or `Failed { reason }`, worked out from the live `AcpSession` or `ClaudeProcess`.
    - When the process exits, the state becomes `Stopped`. That includes a closed console window.
    - A Claude Code process that exits within 10 seconds of starting gives `Failed { reason: "Claude Code exited right after starting. Run claude once in a terminal to check that you are logged in." }`, because its console output is lost when the window closes.
  - **Commands:**
    - `task_open_repo(path) -> Result<RepoView, String>` opens the registry. A path that is not a repository's main top level gives C-33's `NotARepo` message;
    - `task_close_repo(repo)` stops that repository's agents and closes its registry;
    - `task_list(repo) -> RepoView`, where each task also gets its run state;
    - `task_create(repo, title, profile, base_ref) -> Result<TaskView, String>`. It creates the task, then starts its agent:
      - an ACP profile goes through `AcpManager` with the task id. The returned `TaskView` carries the 006 session id, so the panel can show the session's output;
      - `claude-code` goes through the C-85 launcher.
      - If starting fails, the task is kept with run state `Failed`, and can be started again;
    - `task_start(repo, id)` and `task_stop(repo, id)`;
    - `task_remove(repo, id, force, delete_branch)`, which first stops the agent;
    - `task_adopt(repo, path, title, profile)`. The app derives `agent` from the C-86 table for that profile.
  - **`repo`:** every command after `task_open_repo` takes the canonical path that `RepoView.repo` returned. Any other value gives `Repository not open`.
  - **Views:**
    - `RepoView { repo: String, tasks: Vec<TaskView>, orphans: Vec<OrphanView>, recovered_from: Option<String>, read_only: bool }`;
    - `TaskView { id, title, profile, branch, worktree, run: RunState, session: Option<String>, own_hooks: bool }`;
    - `OrphanView { path, branch, adoptable }`.

    They are local to `apps/desktop`, not contracts.
  - **Starting:**
    - `task_start` on a running task gives `Already running`;
    - a stored profile that is not in the C-86 table gives `Unknown profile`.
  - **ACP sessions:** the 006 `AcpManager` gets `start(profile_id, folder, task: Option<TaskId>, sink)`. Tasks pass their id. 006's `acp_start` passes `None`.
  - **Removing:** `task_remove` stops the agent, then waits up to 5 seconds for the process to exit before calling the registry. On Windows, a process whose working directory is inside the worktree blocks `git worktree remove`. If the process is still alive after 5 seconds, the error is `Agent did not stop`.
  - **Base ref:** empty means `HEAD`. Otherwise the text is passed to C-38's checks.
  - **Limits:**
    - at most 4 open repositories;
    - one running agent per task;
    - the 8-session cap of C-73 applies to the ACP tasks.
  - **Permissions:** each command gets its own permission file. The C-08 allow-list grows by exactly `allow-task-open-repo`, `allow-task-close-repo`, `allow-task-list`, `allow-task-create`, `allow-task-start`, `allow-task-stop`, `allow-task-remove` and `allow-task-adopt`.
  - **On exit:** the app stops every running agent.
  - Tests in `src-tauri`:
    - `c87_create_starts_fake_agent`, with the `e2e-fake-acp` feature;
    - `c87_failed_start_keeps_task`;
    - `c87_remove_stops_agent_first`, which checks that the process has exited before `git worktree remove` runs;
    - `c87_repo_must_be_open`;
    - `c87_claude_quick_exit_is_failed`, which uses the C-85 test binary;
    - `c87_run_state_not_persisted`;
    - the updated `c08_capabilities_minimal`.

- **C-88: Tasks panel (minimal).** The shell gets a panel, `data-testid="tasks-panel"`.
  - **Opening a repository:** a repository field and an `Open` button.
    - If `recovered_from` is set, a notice says that the task file was damaged and backed up.
    - If `read_only` is set, a notice says that a newer Colmena wrote the file, and the create, adopt and remove buttons are disabled.
  - **Creating a task:** a title field, a profile picker (C-86, with not-installed profiles disabled), a base ref field whose placeholder is `HEAD`, and a `Create task` button.
  - **The task list:** one row per `Active` task, `data-testid="task-row"` with `data-task-id`. Each row shows:
    - the title, the branch and the profile;
    - the run state;
    - the buttons `Start` or `Stop`, plus `Remove`.

    For an ACP task, the row also has `Open session`, which selects the session in the 006 panel.
  - **Removing:** a confirmation dialog with `force` and `delete_branch` checkboxes, both off by default. It shows feature 004 errors such as `Dirty` in plain words.
  - **Claude Code tasks:** the row says that Claude Code runs in its own window. When `own_hooks` is true, it adds `using your own hook settings`.
  - **Orphans:** a section listing them, each with `Adopt` when it is adoptable. To remove an orphan, the user adopts it and then removes the task. A non-adoptable orphan only shows its path and branch, and the user can remove it with git.
  - Test: a component test, `c88_tasks_panel`, next to the source, with a mocked `invoke`.

### End-to-end (T4)

- **C-89:** Test `c89_task_with_fake_agent`. It uses the same fake-agent setup as C-77, with a temporary repository that has one commit.
  1. It opens the repository in `tasks-panel`, then creates a task titled `E2E task` with the `fake` profile.
  2. A `task-row` with `data-task-id="e2e-task"` appears, and the run state is `Running`.
  3. Within 5 seconds, a `bus-row` with `data-agent-id="colmena:core"` is visible, and so is a `bus-row` whose `data-agent-id` starts with `fake:`.
  4. The worktree folder exists on disk.
  5. The test stops the task, then removes it with `delete_branch` checked. The row disappears, and the folder is gone.

### Manual check

- **C-90:** (Replaced by feature 014's C-153 once the terminal lands.) On Windows, with Claude Code installed and logged in:
  - creating a `claude-code` task opens a console window with Claude Code in the task's worktree;
  - its hook events appear in the bus with that task id;
  - closing the window turns the run state to `Stopped`.

  This is a manual criterion. The orchestrator adds it to `docs/specs/manual-criteria.md`, and the T3 PR records the Claude Code version used. It also checks that a user who already has `colmena-hook` in their own settings does not get each event twice.

## Out of scope

- An embedded terminal for Claude Code, which comes in feature 014 with a ConPTY in the core.
- Choosing a project from a list, and connecting or disconnecting a project, which is feature 013.
- Creating a task from a spec task row, which comes in a later feature, after the spec panel of feature 011 (T6 and T7). `TaskRecord` can gain a `spec_task` field then.
- Cursor, Copilot, Antigravity and other agents.
- Moving a task to another agent, or a fallback inside a task.
- Containers, which come in v2.
- Killing agents that survive an app crash. See the known gap in feature 006's plan.
