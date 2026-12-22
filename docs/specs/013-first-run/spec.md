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
- the project's worktree base folder, when it is left empty (its parent, such as `C:\colmena\wt`, stays);
- the project's entry in Colmena's settings.

What stays, on purpose:
- worktrees with uncommitted changes, and unmerged branches: they are listed, and the user decides;
- the shared hook settings file `<data_dir>/claude/colmena-hooks.json` (feature 007), which no repository refers to; it goes when Colmena is uninstalled;
- anything the user put in the repository, such as `.colmena/results/` (feature 011).

## Disconnecting and the never-reuse rule

Feature 007 keeps removed tasks as tombstones, so a slug is never reused in a repository. Disconnecting deletes the task file, tombstones included, so a project connected again starts fresh and may reuse old slugs. That is accepted: Colmena stores no history per task yet, so nothing can mix. When event storage arrives, disconnecting must delete that project's history too.

## Trust model

- **Paths from the webview** (the typed folder, and the root passed to disconnect) are untrusted, as in features 004 and 007, and are checked by the command (C-131). A path from the folder picker is checked the same way. The folder picker is opened from Rust, so the webview has no dialog permission.
- **The settings file** is in the user's app data and is read as untrusted: a damaged file is backed up and replaced with defaults, as feature 007 does for the task file.
- **Agent detection** only looks for programs on `PATH` (feature 006 C-73's rules) and may run `<program> --version` with a 3-second timeout. It never runs anything else.

## Acceptance criteria

Criterion ids continue from feature 010 (C-126). Every criterion needs a test whose name or doc comment contains its id. UI tests follow feature 009's rules (Vitest, Testing Library, `@testing-library/user-event`, `TZ=UTC`, plain text only).

### Components (T1)

Both components live in `@colmena/office`, each in its own file with its own CSS and test file. They and their types are exported from `ui/office/src/index.ts` and added to `c91_package_exports`: `FirstRunWizard`, `FirstRunWizardProps`, `WizardMode`, `ProjectCheck`, `AgentInfo`, `DisconnectDialog`, `DisconnectDialogProps`, `DisconnectTask`, `DisconnectOptions`, `DisconnectResult`.

- **C-127: `FirstRunWizard`** (`src/components/FirstRunWizard.tsx`).

  ```ts
  type WizardMode = "first-run" | "connect";
  type ProjectCheck = { ok: true; root: string; name: string; branch?: string } | { ok: false; error: string };
  type AgentInfo = { id: "claude-code" | "grok-build" | "opencode"; name: string; installed: boolean; version?: string };
  type FirstRunWizardProps = {
    mode: WizardMode;
    canPickFolder: boolean;
    onPickFolder(): Promise<string | null>;       // null when the user cancels
    onCheckProject(path: string): Promise<ProjectCheck>;
    onDetectAgents(): Promise<AgentInfo[]>;
    onTryDemo(): void;                             // only used in "first-run" mode
    onFinish(result: { project?: string }): void; // the checked root, or none when skipped
    onCancel?(): void;                             // only used in "connect" mode
    error?: string;                                // shown by the app when saving failed
  };
  ```

  - **Frame:** a dialog, `data-testid="first-run"`, `role="dialog"`, `aria-modal="true"`, `aria-labelledby` pointing at the current step's heading, which has `data-testid="wizard-heading"` and receives focus when its step appears.
    - The step indicator, `data-testid="wizard-step"`, reads "Step N of 4" in `"first-run"` mode. In `"connect"` mode steps 2 to 4 are numbered 1 to 3: "Step N of 3".
    - When `error` is set, it is shown in `role="alert"`, `data-testid="wizard-error"`.
    - Escape does nothing in `"first-run"` mode. In `"connect"` mode it calls `onCancel`, as does a "Cancel" button, `data-testid="wizard-cancel"`, shown only in that mode.
  - **Step 1, Welcome** (`"first-run"` mode only): heading "Welcome to Colmena". Text: "Colmena shows what your AI agents are doing and lets you give them work, each in its own copy of your project." and "You can look around first with simulated agents, or connect your project now." Buttons "Try demo mode" (`data-testid="wizard-demo"`, calls `onTryDemo`) and "Connect a project" (`data-testid="wizard-next"`, goes to step 2).
  - **Step 2, Project:** heading "Your project". The first step in `"connect"` mode.
    - A text field "Project folder", `data-testid="first-run-folder"`.
    - When `canPickFolder` is true, a button "Choose folder…", `data-testid="wizard-pick"`, calls `onPickFolder`; a non-null result replaces the field's text. A rejected promise shows "Could not open the folder picker." in `data-testid="wizard-check-error"`.
    - A button "Check", `data-testid="wizard-check"`, and Enter in the field call `onCheckProject` with the field's text trimmed. With an empty field, "Check" is disabled and Enter does nothing.
    - **While checking:** the text "Checking…" and every button of the step disabled.
    - **`ok: true`:** `data-testid="wizard-check-result"` shows exactly "Found <name>" or, with a branch, "Found <name> on branch <branch>". "Next" is enabled.
    - **`ok: false`:** the error in `role="alert"`, `data-testid="wizard-check-error"`; "Next" stays disabled. A rejected promise shows "Could not check this folder." there.
    - **Stale result:** editing the field after a check clears the result and the error, and disables "Next" again, so a root that was not checked cannot be used.
    - Buttons: "Next" (`data-testid="wizard-next"`), "Skip for now" (`data-testid="wizard-skip"`, goes to step 3 with no project), and, in `"first-run"` mode only, "Back" (`data-testid="wizard-back"`, to step 1).
  - **Step 3, Agents:** heading "Your agents".
    - Each time the step is entered (including after Back and Next), it calls `onDetectAgents` once, showing "Checking…" while it runs. "Check again" (`data-testid="wizard-recheck"`) calls it again.
    - One row per agent, in the order given, `data-testid="first-run-agent"` with `data-agent-id` and `data-installed` (`"true"` or `"false"`), showing the name and either "Installed", "Installed (<version>)" when a version is present, or "Not found".
    - A missing agent also shows a fixed hint, as text, never a link: Claude Code "Install Claude Code, then run claude once to log in."; Grok Build "Install Grok Build, then run grok once to log in."; OpenCode "Install OpenCode, then run opencode once to set it up."
    - When the list is empty or none is installed: "No agents found. You can still use demo mode, and connect agents later."
    - A rejected promise shows "Could not check for agents." in `role="alert"`.
    - "Next" is always enabled. "Back" returns to step 2.
  - **Step 4, Done:** heading "Ready". With a project: "Colmena will open <name>." Without: "You can connect a project later from the Projects menu." A button "Open Colmena", `data-testid="wizard-finish"`, calls `onFinish` with the checked root or none. "Back" returns to step 3.
  - **Once only:** after `onTryDemo` or `onFinish` has been called, the buttons stay disabled, so a double click never calls them twice. They are enabled again when the `error` prop becomes set or changes to a different non-empty value, so the user can try again. The app clears `error` when the user tries again.
  - Tests: `c127_welcome_and_demo`, `c127_step_indicator_and_modes`, `c127_back_and_next`, `c127_escape`, `c127_pick_folder` (including `canPickFolder: false` and a rejected picker), `c127_check_ok_and_error`, `c127_check_rejected`, `c127_enter_checks_and_empty_field`, `c127_stale_result_disables_next`, `c127_skip_project`, `c127_agents_rows_and_hints`, `c127_agents_called_on_each_entry`, `c127_agents_rejected`, `c127_none_installed`, `c127_finish_with_and_without_project`, `c127_once_only`, `c127_error_prop` (buttons enabled again after a new error), `c127_text_is_plain` (a project name and an error containing `<script>`).

- **C-128: `DisconnectDialog`** (`src/components/DisconnectDialog.tsx`).

  ```ts
  type DisconnectTask = { id: string; title: string; branch: string; worktree: string };
  type DisconnectOptions = { removeWorktrees: boolean; deleteBranches: boolean };
  type DisconnectResult = {
    removed: { id: string; branchDeleted: boolean }[];             // every worktree removed
    failed: { id: string; reason: string }[];                      // worktrees kept
    branchesKept: { id: string; branch: string; reason: string }[];
    forgotten: boolean;                                            // Colmena forgot the project
    notForgottenReason?: string;                                   // fixed text from the app (C-131)
  };
  type DisconnectDialogProps = {
    projectName: string;
    tasks: DisconnectTask[];
    onConfirm(options: DisconnectOptions): Promise<DisconnectResult>;
    onClose(): void;
  };
  ```

  - A dialog, `data-testid="disconnect-dialog"`, `role="dialog"`, `aria-modal="true"`, heading "Disconnect <projectName>", which receives focus on open.
  - **Before confirming:**
    - the text "Colmena will forget this project and its tasks. Your files and your git history are not touched.";
    - when there are tasks: a checkbox "Also remove the worktrees Colmena made (N)" (`data-testid="disconnect-worktrees"`), unchecked, followed by the list of tasks, each showing its title, branch and folder; and a checkbox "Also delete their branches when they are merged" (`data-testid="disconnect-branches"`), disabled and unchecked until the first is checked, with the note "Branches that are not merged are always kept.";
    - when there are tasks and the first checkbox is unchecked, the "Disconnect" button is disabled and the note "Colmena can only forget this project once its worktrees are removed. Check the box above to remove them." is shown;
    - with no tasks, neither checkbox nor note is shown, and "Disconnect" is enabled.
  - Buttons "Disconnect" (`data-testid="disconnect-confirm"`, calls `onConfirm` once) and "Cancel" (`data-testid="disconnect-cancel"`, calls `onClose`). Escape also calls `onClose` before confirming.
  - **While running:** "Disconnecting…", every button disabled, and Escape ignored.
  - **After:** a summary, `data-testid="disconnect-result"`:
    - "Removed N worktrees." (with N the length of `removed`; "Removed 1 worktree." for one; omitted for zero) and "Deleted M branches." (with M the entries whose `branchDeleted` is true; "Deleted 1 branch." for one; omitted for zero);
    - under the heading "Kept, because they need your attention:", one line per `failed` entry, "<title>: <reason>", taking the title from `tasks` by id, or the id when it is not there;
    - under "Branches kept:", one line per `branchesKept` entry, "<branch>: <reason>";
    - when `forgotten` is true: "Colmena has forgotten this project." Otherwise `notForgottenReason`, or "Colmena still remembers this project." when that is missing;
    - a "Close" button (`data-testid="disconnect-close"`, calls `onClose`). Escape also closes.
  - A rejected promise shows "Disconnecting failed." in `role="alert"` and enables the buttons again.
  - Tests: `c128_before_text_and_list`, `c128_disconnect_needs_worktrees_box`, `c128_branches_needs_worktrees`, `c128_no_tasks`, `c128_confirm_passes_options`, `c128_running_state`, `c128_result_summary_and_plurals`, `c128_failed_title_lookup`, `c128_not_forgotten_reason`, `c128_escape_before_and_after`, `c128_rejected`, `c128_text_is_plain`.

### Core (T2)

- **C-129: Forgetting a repository.** `TaskRegistry::forget(self) -> Result<ForgetReport, TaskError>` in `colmena_core::tasks` (feature 007). This spec adds the variant `TaskError::HasActiveTasks { ids: Vec<String> }` to 007's list.
  - **Refusals, with nothing deleted:** `ReadOnly` when the registry is read-only; `HasActiveTasks { ids }` while any record is `Active`.
  - **What it deletes**, while holding the registry lock (C-83), in this order:
    1. the task file `<data_dir>/tasks/<repo-key>.json`, when it exists;
    2. the leftover temporary file of an atomic write for that repo-key, when one exists;
    3. every file in `<data_dir>/tasks/` (that folder only, no subfolders) whose name is exactly `<repo-key>.json.corrupt-` followed by anything;
    4. the worktree base folder (`WorktreeManager::base_dir()`), with `remove_dir` (never a recursive delete), only if `symlink_metadata` shows a real directory (not a link, junction or other reparse point) and it is empty.
  - Entries that are links, junctions or reparse points are skipped and never followed. Files of other repo-keys and any other file are never touched. The parent of the base folder (for example `C:\colmena\wt`) is left in place.
  - **Errors:** if a deletion fails with an I/O error, `forget` stops there and returns `TaskError::Io`. What was already deleted stays deleted. Calling `forget` again on a freshly opened registry finishes the job, because every step tolerates a missing file.
  - `ForgetReport { file_deleted: bool, backups_deleted: usize, base_dir_removed: bool }`. A missing task file gives `file_deleted: false`, not an error.
  - **Event:** on success, one core event as in 007 C-83: `kind: note`, `activity: idle`, `source: core`, the agent `colmena:core`, the fixed text "Project disconnected", and **no** `task`, `worktree` or `branch`.
  - Tests: `c129_refuses_with_active_tasks`, `c129_refuses_read_only`, `c129_deletes_file_temp_and_backups`, `c129_leaves_other_repo_keys_and_files`, `c129_missing_file_is_not_an_error`, `c129_removes_empty_base_dir_only` (a base folder with content is kept), `c129_does_not_follow_links` (a junction or link as base folder or as a backup name, where the test can create one), `c129_event_fixed_text`, `c129_reconnect_starts_fresh` (after `forget`, `open` gives an empty registry and the same slug can be created again).

### App (T3)

- **C-130: Settings.** The app keeps `<data_dir>/settings.json`, with `data_dir` as in feature 007.
  - **Test aid:** `COLMENA_DATA_DIR` replaces `data_dir` when it is set to an absolute path; any other value is ignored. It exists for tests.
  - Content, version 1: `{ "v": 1, "first_run_done": bool, "projects": [string] }`. `projects` holds canonical repository roots (C-131), each at most 1,024 characters, at most 32 entries. Duplicates read from the file are removed silently.
  - Written atomically (a temporary file in the same folder, then rename), at most 64 KiB.
  - **Reading, as untrusted:**
    - a file that does not parse, is over 64 KiB, has an entry over 1,024 characters or more than 32 entries, or has `v` that is not a positive integer, is renamed to `settings.json.corrupt-<ts>` (at most 5 kept, oldest deleted first) and replaced with the defaults `{ v: 1, first_run_done: false, projects: [] }`;
    - a file with `v` greater than 1 is left untouched, as 007 does for its task file: the app reads `first_run_done` and `projects` if they are well formed, never writes the file, does not show the wizard, and disables "Connect a project…" and "Disconnect" with the note "A newer version of Colmena manages these settings." The commands that write, `first_run_complete` and `project_disconnect`, also refuse with that text, so nothing is written even if the UI is bypassed.
  - Tests in `src-tauri`: `c130_defaults_when_missing`, `c130_atomic_write`, `c130_damaged_file_backed_up`, `c130_limits`, `c130_duplicates_removed`, `c130_newer_version_read_only`, `c130_data_dir_env`.

- **C-131: Commands.**
  - **Paths from the webview** (`project_check`, `first_run_complete`, `project_disconnect`) are rejected when longer than 1,024 characters or when they contain NUL or other control characters. They are canonicalised with `dunce`, so `root` has no `\\?\` prefix and matches 007's `RepoView.repo`.
  - `app_settings() -> SettingsView { first_run_done, projects, read_only }`.
  - `project_check(path) -> ProjectCheck` (the C-127 type, in serde form): the path must be the main top level of a git repository, by feature 004's rules (C-33's `NotARepo` message otherwise). `name` is the folder name, cut to 255 characters with control characters removed. `branch` is read from `HEAD` as in 005 C-46.
  - `first_run_complete(project: Option<String>) -> Result<(), String>`: with a project, it runs the `project_check` rules first and fails with the check's error, leaving the settings unchanged. Adding a project that is already in `projects` changes nothing. With 32 projects already, it fails with "Too many projects (32)". On success it sets `first_run_done`.
  - `agents_detect() -> Vec<AgentInfo>`, always in the order Claude Code, Grok Build, OpenCode:

    | Program | `id` | `name` |
    | --- | --- | --- |
    | `claude` | `claude-code` | Claude Code |
    | `grok` | `grok-build` | Grok Build |
    | `opencode` | `opencode` | OpenCode |

    - `installed` is true when 006's `resolve_program` finds the program. A `.cmd` or `.bat` result is allowed, as in 006 C-73, because the only argument is the constant `--version`.
    - When found, it runs `<program> --version` with null stdin and stderr, `CREATE_NO_WINDOW`, the system temporary folder as working directory, and no shell of its own. It reads at most 4 KiB of stdout, decoded lossily, and keeps the first line, cut to 64 characters with control characters removed, as `version`.
    - Each check has a 3-second timeout; on timeout the process tree is stopped with 006's `kill_tree`. A timeout or failure leaves `version` out but keeps `installed: true`.
    - The three checks run in parallel, so the call takes at most about 3 seconds.
  - `pick_folder() -> Option<String>`: opens the system folder picker from Rust, with `tauri-plugin-dialog`'s Rust API (a blocking folder pick, run off the main thread). The webview gets no dialog permission of its own. The result still goes through `project_check`.
  - `project_disconnect(root, remove_worktrees, delete_branches) -> DisconnectResult`:
    - `root` must be in `projects`; otherwise the error is "Project not connected". A second call for the same project while one runs gets "Already disconnecting".
    - **Stale project:** if opening the project's `WorktreeManager` fails with 004's `NotARepo` (the folder is gone, or is no longer a repository's main top level), only the entry in `projects` is removed. The webview gets a normal `DisconnectResult`, with empty lists, and the result has `forgotten: false` with `notForgottenReason` "The project folder is gone, so only Colmena's list was updated." The task file of that repo-key, if any, stays.
    - Otherwise:
      1. it opens the project's registry if it is not open (007 `task_open_repo`) and stops every running agent of that project (007 C-87);
      2. when `remove_worktrees`, it removes each `Active` task with `task_remove(force: false, delete_branch: delete_branches)`. A worktree that fails goes into `failed` with one of the reasons "Has uncommitted changes", "Worktree is locked", "Agent did not stop" or "Could not remove". When the worktree is removed but the branch is not merged (004 and 007 `BranchNotMerged`), the task goes into `removed` with `branchDeleted: false` **and** into `branchesKept` with the reason "Not merged";
      3. it calls `TaskRegistry::forget` (C-129). On success, the project leaves `projects`, its registry is closed (007 `task_close_repo`), and `forgotten` is true. Otherwise `forgotten` is false, the project stays, and `notForgottenReason` is: for `HasActiveTasks`, "Some worktrees are still there. Fix the ones listed and disconnect again."; for `ReadOnly`, "A newer version of Colmena manages this project, so it was not changed."; for `Io`, "Colmena could not delete all of its files for this project. Try again.".
  - **Permissions:** one permission file per command: `allow-app-settings`, `allow-first-run-complete`, `allow-project-check`, `allow-agents-detect`, `allow-pick-folder`, `allow-project-disconnect`. The C-08 allow-list grows by exactly these six; the PR writes the full resulting list in `c08_capabilities_minimal`.
  - Tests in `src-tauri`: `c131_path_bounds`, `c131_project_check`, `c131_first_run_complete_rules`, `c131_agents_detect_with_fake_path` (a temporary folder as `search_path` with fake programs: one that prints a version, one that hangs and is stopped after 3 seconds, one missing), `c131_disconnect_requires_connected_project`, `c131_disconnect_one_at_a_time`, `c131_disconnect_all_clean`, `c131_disconnect_with_dirty_worktree_keeps_project`, `c131_disconnect_unmerged_branch_kept`, `c131_disconnect_stale_project` (a deleted folder, and a folder whose `.git` was removed), `c131_commands_refuse_when_settings_read_only`, and the updated `c08_capabilities_minimal`.

- **C-132: The flow in the app.**
  - **First run:** when `first_run_done` is false and the settings are not read-only, the app shows `FirstRunWizard` in `"first-run"` mode over the office. The rest of the app is `inert`, so nothing else can be used.
  - **Demo mode at start:** when `COLMENA_DEMO=1` is set, the wizard is not shown and the settings are not changed, so the existing demo e2e tests keep working.
  - **"Try demo mode":** turns demo mode on (003 `set_demo`), then calls `first_run_complete(None)`, then shows the office. If either call fails, the wizard stays open and shows `error` "Could not save your choice. Try again."
  - **"Open Colmena":** calls `first_run_complete(project)`, then, with a project, opens it in the tasks panel (007 `task_open_repo`), then shows the office. Failures show the same `error`.
  - **Later starts:** the app opens the first 4 projects of `projects` (007's limit of open repositories) with `task_open_repo`. A project that fails to open stays in the menu, marked "Not available", and can still be disconnected.
  - **More than 4 projects:** projects beyond the first 4 are listed in the menu as "Not open", each with an "Open" entry. Opening one when 4 are open first closes the least recently used open project (007 `task_close_repo`, which stops its agents only after the user confirms "Close <name>? Its running agents will be stopped."). Disconnecting a project that is not open opens it temporarily, to list its tasks in the dialog, under the same limit (closing the least recently used one first, with the same confirmation, when 4 are open). It is closed again when the dialog closes without a successful forget; a successful forget closes it anyway. So no more than 4 registries are ever open.
  - **Projects menu:** a button "Projects" in the header opens a menu with "Connect a project…", which shows the wizard in `"connect"` mode (its "Open Colmena" adds the project and opens it; a project that is already connected is just opened, with no duplicate entry), and one "Disconnect <name>" entry per project, which opens `DisconnectDialog` with that project's `Active` tasks.
  - **Existing tests:** T3 keeps every existing `apps/desktop` test and e2e test green. Tests that mount the app give it settings with `first_run_done: true`, through a mocked `app_settings`. If an e2e test that runs without `COLMENA_DEMO=1` meets the wizard, T3's PR also sets `COLMENA_DATA_DIR` in the e2e runner configuration to a temporary folder seeded with `first_run_done: true`. That one change in `tests/e2e/` is allowed for T3 and must be explained in the PR.
  - Tests in `apps/desktop`: `c132_wizard_on_first_run`, `c132_no_wizard_when_done`, `c132_no_wizard_with_demo_env`, `c132_rest_is_inert`, `c132_demo_path`, `c132_open_project_path`, `c132_save_error_keeps_wizard`, `c132_later_start_opens_projects`, `c132_more_than_four_projects`, `c132_connect_existing_project_no_duplicate`, `c132_connect_later`, `c132_disconnect_entry` (all with mocked commands).

### End-to-end (T4)

- **C-133: First run.** Test `c133_first_run_then_demo`: the app starts with `COLMENA_DATA_DIR` set to a new empty temporary folder and without `COLMENA_DEMO`. `first-run` is visible within 5 seconds. Clicking `wizard-demo` closes it, and within 5 seconds `agent-roster` (009) has at least one `roster-agent`. After the app is restarted with the same `COLMENA_DATA_DIR`, `first-run` is not shown.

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
