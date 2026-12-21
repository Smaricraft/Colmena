# Feature 004: plan

## Layout

```
core/src/worktrees/mod.rs       WorktreeManager, Worktree, CreateWorktree, RemoveOptions, WorktreeError
core/src/worktrees/git.rs       the only place that runs git: argument arrays, -c core.longpaths=true, timeouts
core/src/worktrees/porcelain.rs parser for `git worktree list --porcelain`
core/tests/worktrees.rs         integration tests on temporary repositories
```

## Technical choices

- **git CLI, not libgit2 or gix.** `git worktree add/remove` is the reference implementation, it handles `core.longpaths`, and it is already installed wherever Colmena runs. `gix` support for worktrees is still incomplete.
- **Serialization:** one `Mutex` per repository root inside the manager. Git takes its own locks, but parallel `worktree add` calls can still race on `.git/worktrees`.
- **Timeouts:** each git call is killed after 60 seconds and returns `Git { code: None, … }`.
- **Temporary repositories in tests:** `tempfile`, as a dev-dependency only. Base folders live under the temporary folder, never under `C:\colmena`.

## Ownership

`core/` is critical code, so the task goes to Claude. The PR needs the `security` label and Grok Bot's review, because it runs external processes.
