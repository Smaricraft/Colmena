# Feature 004: Worktree management in the core

- **Status:** Ready once feature 002 (contracts) is merged, because it uses `AgentKind`.
- **Stories:** US-03
- **Decisions:** none new. It follows the handoff: short worktree paths and `core.longpaths` on Windows.

## Summary

The core can create, list and remove git worktrees for tasks, safely and on Windows. One task gets one worktree on one branch, `<prefix>/<slug>`, under a short base folder. There is no UI yet: feature 007 ("create a task") wires this to a button, to launching an agent and to a task id.

## Trust model

- **Trusted:** the repository is the user's own. Opening a worktree runs its hooks (for example `post-checkout`) exactly as a normal `git checkout` would.
- **Untrusted:** the values that come from the UI or from agents: `slug`, `base_ref` and the `path` given to `remove`.
- **Hardening:** whatever the repo config says, every git call disables `core.fsmonitor`, so a daemon set by repo config never starts.

## Acceptance criteria

Criterion ids continue from feature 003. Every criterion needs a test whose name or doc comment contains its id. All the tests use a temporary git repository that the test itself creates, under the OS temporary folder, never under `C:\colmena`.

### Requirements

- Git 2.36 or later, found once at start-up.
- `WorktreeManager::new` resolves `git` to an absolute path and checks `git version`.
- An older or missing git returns `GitTooOld { found }` or `GitNotFound`.
- Tests that need git skip with a message when git is missing, and fail when it is too old.

### Criteria

- **C-33: Create.**
  - `colmena_core::worktrees::WorktreeManager::new(repo_root: &Path, base_dir: Option<PathBuf>)` manages the worktrees of one repository.
  - **Paths:** `repo_root` is canonicalised, and must be the top level of the main worktree, or the error is `NotARepo`.
  - **Base folder:** without `base_dir`, the base is `C:\colmena\wt\<repo-key>` on Windows. If that cannot be created, the base is `%LOCALAPPDATA%\colmena\wt\<repo-key>`. On other systems it is `~/.colmena/wt/<repo-key>`.
  - **Repo key:** `<repo-key>` is:
    - the last component of the canonical `repo_root`, lowercased;
    - with every character outside `[a-z0-9]` turned into `-`;
    - cut to 16 characters;
    - then `-`, and the first 8 hex digits of the FNV-1a 64-bit hash of the canonical `repo_root` (UTF-8, `\` separators on Windows).
    - Two repositories with the same folder name therefore get different bases.
  - **Request:** `create(CreateWorktree { agent: AgentKind, slug: String, base_ref: String }) -> Result<Worktree, WorktreeError>` creates the folder `<base>/<slug>` on a new branch `<prefix>/<slug>`, starting at `base_ref`.
  - **Branch prefix:** the prefix comes from the `AgentKind` of spec 002:

    | `AgentKind` | Prefix |
    | --- | --- |
    | `claude_code` | `claude` |
    | `cursor` | `cursor` |
    | `grok_build` | `grokbuild` |
    | `opencode` | `opencode` |
    | `copilot` | `copilot` |
    | `antigravity` | `antigravity` |
    | `gemini` | `gemini` |
    | `codex` | `codex` |
    | `other`, including values read through `#[serde(other)]` | `other` |

  - **Result:** `Worktree { path: PathBuf, branch: Option<String>, head: Option<String>, detached: bool, locked: bool, prunable: bool, main: bool, managed: bool }`.
    - `branch` is the short name, without `refs/heads/`.
    - `head` is the 40-digit commit id; it is `None` for an unborn branch.
    - `create` returns `managed: true`.
  - Tests: `c33_create_worktree`, `c33_agentkind_prefix_map`, which covers every variant, and `c33_repo_key_differs_for_same_name`.

- **C-34: List.**
  - `list()` parses `git worktree list --porcelain -z`, so paths with newlines or spaces parse correctly.
  - It handles every porcelain field: `worktree`, `HEAD`, `branch`, `detached`, `bare`, `locked [reason]` and `prunable [reason]`.
  - The first entry is the main worktree (`main: true`).
  - `managed` is true only when the path is inside the base folder, with "inside" as defined in C-35.
  - Git prints `C:/...` with forward slashes on Windows; paths are normalised before they are compared.
  - Tests:
    - `c34_list_real_worktrees`;
    - `c34_parse_porcelain_fixture`, a fixture with every field, including a path that contains a space and a newline.

- **C-35: Remove.**
  - `remove(path: &Path, RemoveOptions { force: bool, delete_branch: bool })` removes a managed worktree.
  - **Inside the base folder:** a path is inside only if all of these hold:
    - Both the path and the base are canonicalised, which resolves `..`, symlinks and junctions, and strips `\\?\` and 8.3 short names on Windows.
    - The base is a strict component prefix of the path. `wt\repo` does not contain `wt\repo-evil`.
    - The comparison is case-insensitive on Windows.
    - The path is not the base folder itself.
  - **Refusals:** `remove` refuses:
    - a path that is not in this repository's own `list()`, with error `NotManaged`;
    - the main worktree, or any path that is not inside the base folder, with error `NotManaged`;
    - a locked worktree, with error `Locked`. `--force` is passed at most once, never `--force --force`;
    - uncommitted or untracked changes, with error `Dirty`, unless `force` is set.
  - **Branch:** `remove` keeps the branch unless `delete_branch` is set. Even then:
    - it only deletes the branch that the worktree had checked out, and only when that branch has the manager's `<prefix>/` form;
    - it uses `git branch -d`, so an unmerged branch is kept and the error is `BranchNotMerged`, after the worktree is already removed;
    - it never deletes `master`, `main`, the repository's current branch, or a branch checked out in another worktree.
  - Tests:
    - `c35_remove_clean`, `c35_refuses_dirty`, `c35_force_removes_dirty`;
    - `c35_refuses_main_and_base`, `c35_refuses_dotdot_and_sibling_prefix`;
    - `c35_refuses_junction_escape`, which uses a symlink on Unix;
    - `c35_refuses_locked`;
    - `c35_keeps_branch_by_default`, `c35_delete_branch_keeps_unmerged`.

- **C-36: Names and paths.**
  - A slug must meet all of these rules:
    - 1 to 40 characters of `[a-z0-9-]`;
    - it does not start or end with `-`, and has no `--`;
    - it is not a Windows reserved name: `con`, `prn`, `aux`, `nul`, `com1` to `com9` or `lpt1` to `lpt9`. This applies on every OS, so that repos stay portable.
  - The branch `<prefix>/<slug>` must pass `git check-ref-format --branch`.
  - On Windows, the full worktree path is at most 80 characters, so that `node_modules` and `target/` stay under the limits. A longer path, which can happen with the `%LOCALAPPDATA%` fallback, gives `PathTooLong { len, max }` before git runs. Other systems have no length limit.
  - An existing folder at `<base>/<slug>` gives `AlreadyExists`. An existing branch with that name gives `BranchExists`. Neither is overwritten.
  - Tests: `c36_slug_rules`, `c36_reserved_names`, `c36_path_too_long`, `c36_existing_dir_or_branch`.

- **C-37: Windows long paths.**
  - Every git call runs with `-c core.longpaths=true`.
  - Windows-only test `c37_long_paths`: a committed file whose full path inside the new worktree is over 260 characters is checked out, and it can be read from Rust.
  - Git handles this itself. Rust's standard library adds the `\\?\` prefix to long absolute paths, so the runner needs no `LongPathsEnabled` registry setting.

- **C-38: Safe git calls.**
  - **No shell:** git runs only through `std::process::Command`, with the absolute git path and an argument array.
  - **Environment:**
    - `current_dir` is always `repo_root`;
    - `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_OBJECT_DIRECTORY`, `GIT_CONFIG`, `GIT_CONFIG_PARAMETERS`, `GIT_CONFIG_COUNT`, `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_SYSTEM`, `GIT_CONFIG_NOSYSTEM`, `GIT_EXEC_PATH` and every `GIT_CONFIG_KEY_*` and `GIT_CONFIG_VALUE_*` are removed, with names compared case-insensitively (environment names are case-insensitive on Windows);
    - `GIT_TERMINAL_PROMPT=0` is set.
  - **Base ref:** before anything else, `base_ref` is resolved with `git rev-parse --verify --end-of-options <base_ref>^{commit}`. Only the resulting 40-digit id reaches `worktree add`. A base ref that does not resolve gives `BadBaseRef`.
  - **Exact layouts:**
    - `git … worktree add -b <branch> -- <path> <sha>`;
    - `git … worktree remove [--force] -- <path>`;
    - `git … branch -d -- <branch>`.
  - **Leading `-`:** any `slug`, `base_ref` or `path` that starts with `-` is rejected with `InvalidName` before git runs.
  - Test `c38_rejects_option_injection`, with these inputs:
    - slugs `--upload-pack=x` and `-b`;
    - base refs `--output=x`, `-c` and `HEAD@{-1}..x`;
    - a remove path `--force`.
  - Test `c38_env_is_cleared`: with `GIT_DIR` pointing to another repo in the test process's environment, `create` still acts on `repo_root`.

- **C-39: Concurrency.**
  - All `create` and `remove` calls are serialised through one process-wide map from canonical `repo_root` to a `Mutex`. The lock holds even when several `WorktreeManager` instances share a repository.
  - `list` takes the same lock.
  - Locking between processes is left to git's own lock files.
  - Test `c39_parallel_creates`: 8 parallel `create` calls with different slugs, on two managers for the same repo, all succeed. `list()` then shows exactly 8 managed worktrees.

- **C-40: Typed errors, no panics, timeouts.**
  - **Note:** feature 014 (C-140) adds `WorktreeManager::diff` and a `NoMergeBase` variant.
  - Every operation returns a `WorktreeError`. The variants are `GitNotFound`, `GitTooOld`, `NotARepo`, `InvalidName`, `PathTooLong`, `AlreadyExists`, `BranchExists`, `BadBaseRef`, `Dirty`, `Locked`, `NotManaged`, `BranchNotMerged`, `Timeout`, `Io` and `Git { code: Option<i32>, stderr: String }`, where `stderr` is cut to 4 KiB.
  - Output from git that the parser does not expect is an error, never a panic.
  - Each git call is killed after 60 seconds, which is configurable, and returns `Timeout`. The lock is released.
  - **Output limits:** git's stdout is read up to 8 MiB. Past that, git is killed and the call returns `Git { code: None, stderr }` with a message saying the output was too large. Stderr is read to the end, but only its first 64 KiB are kept, so a talkative hook never makes a call fail.
  - Tests for the limits: `c40_output_cap_fails_clearly` and `c40_reader_stops_at_cap`. For the cleared names: `c38_cleared_vars_ignore_case` and `c38_env_mixed_case_config_is_cleared`.
  - Tests:
    - `c40_git_failure_is_typed`: the internal git runner, called with a subcommand that git rejects, returns `Git` with git's exit code and stderr;
    - `c40_garbage_porcelain_is_typed`: truncated and garbage fixtures;
    - `c40_timeout_releases_lock`: a test hook sets a 1 ms timeout on a slow command, and the next call still works.

## Out of scope

- Linking a worktree to a task id, launching an agent in it, and the "create a task" UI: feature 007.
- Containers: v2.
- Events about worktrees on the bus. Feature 007 decides what to publish.
- Detecting an agent that edits outside its worktree (the "out of lane" alert): feature 010.
- Locking between processes, beyond git's own lock files.
