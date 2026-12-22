# Feature 007: tasks

Issues are created when each task's dependencies are merged.

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1. Task registry in the core | Claude (`critical_code`) | `claude/task-registry` | `core/` | C-79 to C-83 | 002, 003 T1, 004 |
| T2. Claude Code launcher | Grok Build (then `general_code`, skipping Cursor on a quota failure) | `grokbuild/claude-launcher` | `adapters/claude-hooks/` (launcher crate and the shared settings module), plus a one-line root `members` entry | C-84, C-85 | 005 T2, 006 T3 |
| T3. Tasks in the app and tasks panel | Cursor (`ui`; Composer or Grok only) | `cursor/tasks-in-app` | `apps/desktop/` | C-86 to C-88, C-90 | T1, T2, 006 T4 |
| T4. End-to-end task test | OpenCode (`tests` chain; Copilot skipped) | `opencode/e2e-tasks` | `tests/e2e/` | C-89 | T3, 006 T5 |

## Notes

- T1 can run as soon as its dependencies are merged, in parallel with features 005 and 006.
- T2 and T3 run one after the other, because Grok Build and Cursor share a quota pool.
- The amendments to features 005 (C-46 `task`) and 006 (C-71 `task`, C-73 helpers) are done by those features' own tasks, 005 T2, 006 T2 and 006 T3, because they have not started yet.
- C-90 is manual. The orchestrator adds it to `docs/specs/manual-criteria.md`.
- OpenCode cannot push, so the orchestrator pushes `opencode/e2e-tasks`.
