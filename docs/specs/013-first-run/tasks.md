# Feature 013: tasks

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1. First-run assistant and disconnect dialog | Grok Bot Coder (then `ui`) | `grokbot/feat-first-run-ui` | `ui/office/src/components/FirstRunWizard.tsx`, `ui/office/src/components/DisconnectDialog.tsx`, their CSS and test files, `ui/office/tests/c91.test.ts`, `ui/office/src/index.ts` | C-127, C-128 | 009 T1 |
| T2. Forgetting a repository | Claude (`critical_code`) | `claude/task-forget` | `core/` | C-129 | 007 T1 |
| T3. Settings, commands and the flow in the app | Cursor (`ui`; Composer or Grok only) | `cursor/first-run-in-app` | `apps/desktop/` (plus, only if needed, the e2e runner's `COLMENA_DATA_DIR` setting, C-132) | C-130 to C-132 | T1, T2, 006 T3, 007 T3, 009 T5 |
| T4. End-to-end first run | OpenCode (`tests` chain; Copilot skipped) | `opencode/e2e-first-run` | `tests/e2e/` | C-133 | T3 |

## Notes

- T1 gets the `grokbot` label now. If Cursor is free first, the orchestrator may move it, as it did for feature 009.
- T2 touches `core/`, so its PR gets the `security` label and Grok Bot's review. It can be done together with 007 T1 by the same Claude worker, in a separate PR.
- **Shared files:** `src/index.ts` and `tests/c91.test.ts` are also edited by other open `ui/office/` PRs; the second to merge rebases and keeps both.
- C-134 is manual. The orchestrator adds it to `docs/specs/manual-criteria.md`.
- Each PR ends its description with a status line (AGENTS.md, definition of done).
- OpenCode cannot push, so the orchestrator pushes `opencode/e2e-first-run`.
