# Feature 004: Worktree management in the core

- **Status:** Ready. It does not depend on feature 003, but it uses the contracts from 002.
- **Stories:** US-03
- **Decisions:** none new. It follows the handoff: short worktree paths and `core.longpaths` on Windows.

## Summary

The core can create, list and remove git worktrees for tasks, safely and on Windows. One task gets one worktree on one branch, `<ai>/<task>`, under a short base folder. Nothing in the UI yet: feature 007 ("create a task") wires this to a button and to launching an agent.

## Acceptance criteria

Criterion ids continue from feature 003. Every criterion needs a test whose name or doc comment contains its id. All the tests use a temporary git repository made by the test itself, and need `git` on PATH.

- **C-33:** `colmena_core::worktrees::WorktreeManager::new(repo_root, base_dir)` manages the worktrees of one repository.
  - The default `base_dir` is `C:\colmena\wt\<repo-slug>` on Windows. If that folder cannot be created, it falls back to `%LOCALAPPDATA%\colmena\wt\<repo-slug>`. On other systems it is `~/.colmena/wt/<repo-slug>`.
  - `create(CreateWorktree { task: TaskId, agent: AgentKind, slug, base_ref })` creates `<base_dir>/<slug>` on a new branch `<ai>/<slug>`, from `base_ref`. `<ai>` comes from the `AgentKind`: `claude`, `cursor`, `grokbuild`, `opencode`, `copilot`, `antigravity`, `gemini`, `codex` or `other`.
  - It returns `Worktree { path, branch, head, task, managed: true }`.
  - Test `c33_create_worktree`.
- **C-34:** `list()` parses `git worktree list --porcelain`, including detached, locked and prunable entries. Each `Worktree` says `managed: true` only if its path is inside `base_dir`.
  - Test `c34_list_parses_porcelain`: real worktrees, plus a fixture string with every porcelain field.
- **C-35:** `remove(path, RemoveOptions { force, delete_branch })` removes a managed worktree. By default:
  - it refuses a worktree with uncommitted or untracked changes unless `force`;
  - it never deletes the branch unless `delete_branch`;
  - it always refuses the main worktree and any path outside `base_dir`.
  - Tests `c35_remove_clean`, `c35_refuses_dirty`, `c35_refuses_main_and_outside` and `c35_keeps_branch_by_default`.
- **C-36:** Naming rules, each with a `c36_…` test:
  - `slug` is 1 to 40 characters of `[a-z0-9-]` and does not start with `-`;
  - the branch name passes `git check-ref-format --branch`;
  - the full worktree path is at most 80 characters, so that `node_modules` and `target/` fit under Windows limits. A longer path is a typed error.
- **C-37:** On Windows, every git call runs with `-c core.longpaths=true`.
  - Windows-only test `c37_long_paths`: a committed file whose full path inside the new worktree is over 260 characters is checked out and readable.
- **C-38:** Safety:
  - git runs through `std::process::Command` with an argument array. There is no shell anywhere;
  - every user value goes after `--` where git allows it;
  - a value that starts with `-` is rejected before git runs.
  - Test `c38_rejects_option_injection`, with names like `--upload-pack=x` and `-b`.
- **C-39:** Concurrency: the manager serializes git worktree operations on one repository. In test `c39_parallel_creates`, 8 parallel `create` calls with different slugs all succeed, and `list()` then shows exactly 8 managed worktrees.
- **C-40:** Every operation returns a typed `WorktreeError` (`NotARepo`, `InvalidName`, `PathTooLong`, `Dirty`, `NotManaged`, `Git { code, stderr }` and so on), and never panics on git output it does not expect.
  - Test `c40_git_failure_is_typed`: creating on a branch that already exists returns `Git`, with git's stderr.

## Out of scope

- Launching an agent in the worktree, and the "create a task" UI: feature 007.
- Containers: v2.
- Events about worktrees on the bus. Feature 007 decides what to publish.
- Detecting an agent that edits outside its worktree (the "out of lane" alert): feature 010.
