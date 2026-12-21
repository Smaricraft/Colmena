# Feature 004: tasks

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1. Worktree manager in the core | Claude (`critical_code`) | `claude/worktrees` | `core/`, root `Cargo.toml` and `Cargo.lock` for dependencies | C-33 to C-40 | Feature 002 merged |

## Notes

- One task: everything lives in one module of `core/`.
- It can run in parallel with feature 003 T1, because they touch different files in `core/`. If both edit `core/src/lib.rs`, the second PR to merge brings in master first.
- The PR gets the `security` label, because it spawns git processes with user-provided names.
