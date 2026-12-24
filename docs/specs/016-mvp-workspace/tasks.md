# Feature 016: tasks

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1. Terminals in the core (this is 014 T1) (#101) | Claude (`critical_code`) | `claude/core-pty` | `core/` (new `pty` module), `Cargo.lock` | C-135 to C-139 | — |
| T2. Workspace in the app (#102) | Claude developer (`ui` fallback: Cursor is low on tokens on 2026-12-24, and OpenCode, next in the chain, cannot push and needs the orchestrator for every step) | `claude/mvp-workspace`, stacked on `claude/core-pty` | `apps/desktop/` | C-174 to C-178 | T1 |
| T3. Optional new worktree per agent (criteria to be written) | Claude (`critical_code` for the core part) | later | `apps/desktop/` | — | #30, T2 |

## Notes

- **Order:** T1 first. T2 starts from T1's branch and opens its PR against `master`, saying it is stacked on T1's PR. That is a chain of two PRs.
- **Merging:** on 2026-12-24 David asked that nobody merge today. He merges T1, then T2. T1 touches `core/`, so its PR gets the `security` label and needs Grok Bot's review. T2 does not touch `core/` or `contracts/`.
- **Conflicts:** T1 edits `core/src/lib.rs` and `core/Cargo.toml`, as #28 and #30 do. Whichever merges second rebases. T2 edits `apps/desktop/src/App.tsx`, as #96 does. Whichever merges second keeps both buttons.
- **Lockfile:** T1 adds `portable-pty` (decision 0005) and Windows API crates if needed. T2 may add nothing outside `apps/desktop`. The PR lists every dependency change.
- **C-179** is manual. The orchestrator adds it to `docs/specs/manual-criteria.md` when T2 merges.
- Each PR ends its description with a status line (AGENTS.md, definition of done).
