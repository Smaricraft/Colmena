# Feature 013: First-run assistant and reversible project connection

- **Status:**
  - T1 can start now: feature 009 T1 (`@colmena/office`) is merged.
  - T2 needs feature 007 T1 (the task registry).
  - T3 needs T1, T2, feature 006 T3 (process helpers), feature 007 T3 (tasks in the app) and feature 009 T5 (the office in the app).
  - T4 needs T3.
- **Stories:** US-15.
- **Decisions:** none new. This spec allows one exception to feature 007's "a slug is never reused" rule, for a project the user disconnects (see "Disconnecting").

## Summary

A newcomer should get started without any configuration (`docs/vision.md`, "For someone without experience"). On first launch, Colmena shows an assistant with four steps:

1. **Welcome:** what Colmena is, in two sentences, with a "Try demo mode" button for people who want to look before connecting anything.
2. **Project:** the project folder, chosen with the system's folder picker or typed in. Colmena checks that it is a git repository.
3. **Agents:** which of Claude Code, Grok Build and OpenCode are installed, found as Orca does, by looking for their programs.
4. **Done:** the project opens in the office.

Later, the user can **disconnect** a project. Colmena then removes what it made for that project, and nothing else, so the project is as it was before Colmena, apart from the user's own work, which is never deleted.

## What "no trace" means

Colmena never writes inside the user's repository, apart from git's own records of the worktrees and branches Colmena created (feature 004). Colmena's own files live in its data folder (`%LOCALAPPDATA%\colmena` on Windows, feature 007) and in the worktree base folder (feature 004).

After disconnecting a project with both options chosen (C-128), Colmena has removed:
- every worktree it made for that project that has no uncommitted changes;
- the branches of those worktrees that are merged (git's `branch -d`; unmerged branches are kept and listed, because they hold work);
- the project's task file and its damaged-file backups;
- the project's worktree base folder, when it is left empty;
- the project's entry in Colmena's settings.

What stays, on purpose:
- worktrees with uncommitted changes, and unmerged branches: they are listed, and the user decides;
- the shared hook settings file `<data_dir>/claude/colmena-hooks.json` (feature 007), which no repository refers to; it goes when Colmena is uninstalled;
- anything the user put in the repository, such as `.colmena/results/` (feature 011).

## Disconnecting and the never-reuse rule

Feature 007 keeps removed tasks as tombstones, so a slug is never reused in a repository. Disconnecting deletes the task file, tombstones included, so a project connected again starts fresh and may reuse old slugs. That is accepted: Colmena stores no history per task yet, so nothing can mix. When event storage arrives, disconnecting must delete that project's history too.

## Trust model

- **Paths from the webview** (the typed folder) are untrusted, as in features 004 and 007, and are checked by the command. A path from the folder picker is checked the same way.
- **The settings file** is in the user's app data and is read as untrusted: a damaged file is backed up and replaced with defaults, as feature 007 does for the task file.
- **Agent detection** only looks for programs on `PATH` (feature 006 C-73's rules) and may run `<program> --version` with a 3-second timeout. It never runs anything else.

## Acceptance criteria

Criterion ids continue from feature 010 (C-126). Every criterion needs a test whose name or doc comment contains its id. UI tests follow feature 009's rules (Vitest, Testing Library, `@testing-library/user-event`, `TZ=UTC`, plain text only).

### Components (T1)

- **C-127: `FirstRunWizard`.** A presentational component in `@colmena/office`, `src/components/FirstRunWizard.tsx`, with its own CSS and test file, exported from `src/index.ts` and added to `c91_package_exports` with its types.

  ```ts
  type ProjectCheck = { ok: true; root: string; name: string; branch?: string } | { ok: false; error: string };
  type AgentInfo = { id: "claude-code" | "grok-build" | "opencode"; name: string; installed: boolean; version?: string };
  type FirstRunWizardProps = {
    canPickFolder: boolean;
    onPickFolder(): Promise<string | null>;       // null when the user cancels
    onCheckProject(path: string): Promise<ProjectCheck>;
    onDetectAgents(): Promise<AgentInfo[]>;
    onTryDemo(): void;
    onFinish(result: { project?: string }): void; // the checked root, or none when skipped
  };
  ```

  - A dialog, `data-testid="first-run"`, `role="dialog"`, `aria-labelledby` its current step's heading. A step indicator says "Step N of 4".
  - **Step 1, Welcome:** heading "Welcome to Colmena", the text "Colmena shows what your AI agents are doing and lets you give them work, each in its own copy of your project." and "You can look around first with simulated agents, or connect your project now." Buttons "Try demo mode" (`onTryDemo`) and "Connect a project" (next step).
  - **Step 2, Project:** heading "Your project". A text field "Project folder", `data-testid="first-run-folder"`, and, when `canPickFolder`, a button "Choose folder…" that calls `onPickFolder` and puts a non-null result in the field. A button "Check", and Enter in the field, call `onCheckProject`.
    - While checking: "Checking…", buttons disabled.
    - `ok: true`: "Found <name>" and, when present, "on branch <branch>"; "Next" is enabled.
    - `ok: false`: the error in `role="alert"`; "Next" stays disabled.
    - A rejected promise shows "Could not check this folder." in `role="alert"`.
    - "Skip for now" goes to step 3 with no project. "Back" returns to step 1.
  - **Step 3, Agents:** heading "Your agents". On entering, it calls `onDetectAgents` once; "Checking…" while it runs.
    - One row per agent, `data-testid="first-run-agent"` with `data-agent-id` and `data-installed`, showing the name, "Installed" (with the version when present) or "Not found", and for a missing agent a fixed hint: Claude Code "Install Claude Code, then run claude once to log in."; Grok Build "Install Grok Build, then run grok once to log in."; OpenCode "Install OpenCode, then run opencode once to set it up." Hints are text, never links.
    - "Check again" calls `onDetectAgents` again.
    - When none is installed: "No agents found. You can still use demo mode, and connect agents later."
    - "Next" is always enabled. "Back" returns to step 2.
  - **Step 4, Done:** heading "Ready". With a project: "Colmena will open <name>." Without: "You can connect a project later from the menu." A button "Open Colmena" calls `onFinish` with the checked root or none.
  - Escape does nothing: the assistant is closed only by "Try demo mode" or "Open Colmena".
  - Tests: `c127_welcome_and_demo`, `c127_pick_folder`, `c127_check_ok_and_error`, `c127_check_rejected`, `c127_skip_project`, `c127_agents_rows_and_hints`, `c127_check_again`, `c127_none_installed`, `c127_finish_with_and_without_project`, `c127_text_is_plain` (a project name and an error with `<script>`).

- **C-128: `DisconnectDialog`.** A presentational component, `src/components/DisconnectDialog.tsx`, with its CSS and test file, exported and added to `c91_package_exports` with its types.

  ```ts
  type DisconnectTask = { id: string; title: string; branch: string; worktree: string };
  type DisconnectOptions = { removeWorktrees: boolean; deleteBranches: boolean };
  type DisconnectResult = {
    removed: { id: string; branchDeleted: boolean }[];
    failed: { id: string; reason: string }[];       // for example uncommitted changes
    branchesKept: { id: string; branch: string; reason: string }[];  // for example not merged
    forgotten: boolean;                              // the task file was deleted
  };
  type DisconnectDialogProps = {
    projectName: string;
    tasks: DisconnectTask[];
    onConfirm(options: DisconnectOptions): Promise<DisconnectResult>;
    onClose(): void;
  };
  ```

  - A dialog, `data-testid="disconnect-dialog"`, `role="dialog"`, heading "Disconnect <projectName>".
  - **Before:** the text "Colmena will forget this project and its tasks. Your files and your git history are not touched." Then:
    - a checkbox "Also remove the N worktrees Colmena made" (`data-testid="disconnect-worktrees"`), unchecked, followed by the list of tasks (title, branch, folder);
    - a checkbox "Also delete their branches when they are merged" (`data-testid="disconnect-branches"`), disabled until the first is checked, with the note "Branches that are not merged are always kept.";
    - with no tasks, neither checkbox is shown.
  - Buttons "Disconnect" (calls `onConfirm`, then shows the result) and "Cancel" (`onClose`). Escape also cancels, before confirming.
  - **While running:** "Disconnecting…", buttons disabled.
  - **After:** a summary, `data-testid="disconnect-result"`:
    - "Removed N worktrees." and "Deleted M branches.";
    - for each failure, "<title>: <reason>" under "Kept, because they need your attention:";
    - for each kept branch, "<branch>: <reason>" under "Branches kept:";
    - when `forgotten` is false: "Colmena still remembers this project, because some worktrees could not be removed. Fix them and disconnect again.";
    - a "Close" button (`onClose`).
  - A rejected promise shows "Disconnecting failed." in `role="alert"` and enables the buttons again.
  - Tests: `c128_before_text_and_list`, `c128_branches_needs_worktrees`, `c128_no_tasks_no_checkboxes`, `c128_confirm_passes_options`, `c128_result_summary`, `c128_not_forgotten_note`, `c128_rejected`, `c128_text_is_plain`.

### Core (T2)

- **C-129: Forgetting a repository.** `TaskRegistry::forget(self) -> Result<ForgetReport, TaskError>` in `colmena_core::tasks` (feature 007).
  - It refuses with `TaskError::ReadOnly` when the registry is read-only, and with `TaskError::HasActiveTasks { ids }` while any record is `Active`. In both cases nothing is deleted.
  - Otherwise it deletes `<data_dir>/tasks/<repo-key>.json` and its `.corrupt-<ts>` backups (C-79), then removes the worktree base folder (`WorktreeManager::base_dir()`) only if it exists and is empty. It never follows links and never deletes anything else.
  - `ForgetReport { file_deleted: bool, backups_deleted: usize, base_dir_removed: bool }`.
  - It emits one core `note` event with the agent `colmena:core` and the fixed text "Project disconnected" (no path, no title), as C-83 does for other registry events.
  - Tests: `c129_refuses_with_active_tasks`, `c129_refuses_read_only`, `c129_deletes_file_and_backups`, `c129_removes_empty_base_dir_only`, `c129_reconnect_starts_fresh` (after `forget`, `open` gives an empty registry and a slug can be created again).

### App (T3)

- **C-130: Settings.** The app keeps `<data_dir>/settings.json`, with `data_dir` as in feature 007, or `COLMENA_DATA_DIR` when that environment variable is set (used by tests).
  - Content, version 1: `{ "v": 1, "first_run_done": bool, "projects": [string] }`, where `projects` holds canonical repository roots, at most 32, without duplicates.
  - Written atomically (a temporary file in the same folder, then rename), at most 64 KiB.
  - Read as untrusted: a file that does not parse, breaks a limit, or has another `v` is renamed to `settings.json.corrupt-<ts>` (at most 5 kept) and replaced with defaults `{ v: 1, first_run_done: false, projects: [] }`.
  - Tests in `src-tauri`: `c130_defaults_when_missing`, `c130_atomic_write`, `c130_damaged_file_backed_up`, `c130_limits`, `c130_data_dir_env`.

- **C-131: Commands.**
  - `app_settings() -> SettingsView { first_run_done, projects }`.
  - `first_run_complete(project: Option<String>)`: sets `first_run_done`, and adds the project (after the `project_check` rules) to `projects`.
  - `project_check(path) -> ProjectCheck` (the C-127 type, in serde form): the path is canonicalised and must be the main top level of a git repository, by feature 004's rules (C-33's `NotARepo` message otherwise). `name` is the folder name. `branch` is read from `HEAD` as in 005 C-46.
  - `agents_detect() -> Vec<AgentInfo>`: for `claude`, `grok` and `opencode`, `installed` is true when 006's `resolve_program` finds the program. When found, it runs `<program> --version` with a 3-second timeout, no shell, and keeps the first line of stdout, cut to 64 characters and with control characters removed, as `version`. A timeout or a failure leaves `version` out but keeps `installed: true`.
  - `project_disconnect(root, remove_worktrees, delete_branches) -> DisconnectResult`:
    1. stops every running agent of that project (007 C-87);
    2. when `remove_worktrees`, removes each `Active` task with `task_remove(force: false, delete_branch)`. A task that fails goes into `failed` with a short reason ("Has uncommitted changes", "Worktree is locked", "Agent did not stop", or "Could not remove"). A branch that is not merged goes into `branchesKept` with "Not merged";
    3. if no `Active` task is left, calls `TaskRegistry::forget` (C-129) and removes the project from `projects`. Otherwise `forgotten` is false and the project stays connected;
    4. closes the project's registry (007 `task_close_repo`) when forgotten.
  - **Folder picker:** the app adds `tauri-plugin-dialog`, used only for "choose a folder". The chosen path still goes through `project_check`. If the plugin cannot open a dialog, `canPickFolder` is false and only the text field is shown.
  - **Permissions:** one permission file per command (`allow-app-settings`, `allow-first-run-complete`, `allow-project-check`, `allow-agents-detect`, `allow-project-disconnect`), plus the dialog plugin's `dialog:allow-open` only. The C-08 allow-list grows by exactly these; the PR writes the full resulting list in `c08_capabilities_minimal`.
  - Tests in `src-tauri`: `c131_project_check`, `c131_agents_detect_with_fake_path` (a temporary folder on `search_path` with fake programs, one that prints a version, one that hangs past the timeout), `c131_disconnect_all_clean`, `c131_disconnect_with_dirty_worktree_keeps_project`, `c131_disconnect_unmerged_branch_kept`, `c131_first_run_complete`, and the updated `c08_capabilities_minimal`.

- **C-132: The flow in the app.**
  - On start, when `first_run_done` is false, the app shows `FirstRunWizard` over an empty office, and nothing else is interactive.
  - "Try demo mode" turns demo mode on (003 `set_demo`), calls `first_run_complete(None)`, and shows the office.
  - "Open Colmena" calls `first_run_complete(project)`, opens the project in the tasks panel (007 `task_open_repo`) when there is one, and shows the office.
  - The app menu (a small button in the header, "Projects") has "Connect a project…", which opens the wizard at step 2 (steps 2 to 4 only), and one "Disconnect <name>" entry per connected project, which opens `DisconnectDialog` with that project's active tasks.
  - Tests in `apps/desktop`: `c132_wizard_on_first_run`, `c132_demo_path`, `c132_open_project_path`, `c132_connect_later`, `c132_disconnect_entry` (with mocked commands).

### End-to-end (T4)

- **C-133: First run.** Test `c133_first_run_then_demo`: the app starts with `COLMENA_DATA_DIR` set to a new empty temporary folder. `first-run` is visible within 5 seconds. Clicking "Try demo mode" closes it, and within 5 seconds `agent-roster` (009) has at least one `roster-agent`. After the app is restarted with the same `COLMENA_DATA_DIR`, `first-run` is not shown.

### Manual (C-134)

- **C-134: No trace on a real repository.** On a scratch clone of any repository:
  1. connect it through the assistant;
  2. create two tasks; in the first, commit a change and merge its branch into the base branch; leave the second branch unmerged;
  3. disconnect with both options.
  Expected: the result says 2 worktrees removed, 1 branch deleted, and the second branch kept as "Not merged". Afterwards `git worktree list` shows only the main worktree, `git branch` shows the base branch and the unmerged branch only, `git status` is clean, `.git/config` is unchanged from before step 1, the project's task file and worktree base folder are gone, and the project is no longer in Colmena's menu. The result goes in `docs/specs/manual-criteria.md`.

## Out of scope

| Item | Where it goes |
| --- | --- |
| Deleting unmerged branches (`git branch -D`) | Later, with its own explicit confirmation. |
| Installing agents for the user | Not planned: Colmena only detects them. |
| Checking an agent's minimum version | Later; v1 shows the version only. |
| Several projects open at once in the office | Later; feature 007 already allows up to 4 open registries. |
| Uninstalling Colmena and its data folder | The installer's job, later. |
