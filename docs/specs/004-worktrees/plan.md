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
- **Serialization:** a process-wide `OnceLock<Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>>` keyed by canonical `repo_root` (C-39). Git takes its own locks, but parallel `worktree add` calls can still race on `.git/worktrees`.
- **Path checks:** `dunce::canonicalize`, or `std::fs::canonicalize` with the `\\?\` prefix stripped, then component-wise, case-insensitive comparison on Windows (C-35). Each git call also gets `-c core.fsmonitor=false`.
- **Repo key hash:** FNV-1a 64-bit, written inline (about 10 lines), so no hashing dependency is needed.
- **Timeouts:** each git call runs in a child process that is waited for with a deadline. It is killed after 60 seconds and returns `Timeout` (C-40).
- **Temporary repositories in tests:** `tempfile`, as a dev-dependency of `core` only. Base folders live under the temporary folder, never under `C:\colmena`.

## Ownership

`core/` is critical code, so the task goes to Claude. The PR needs the `security` label and Grok Bot's review, because it runs external processes.
