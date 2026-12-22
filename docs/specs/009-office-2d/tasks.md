# Feature 009: tasks

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1 (#54). Package, view model and pure functions | Cursor (moved from Grok Bot) | `cursor/office-model` | `ui/office/` | C-91 to C-94 | — |
| T2 (#61). Office shell and agent roster | Cursor (moved from Grok Bot) | `cursor/office-roster` | `ui/office/src/components/` (`OfficeShell`, `AgentRoster`), `src/index.ts` | C-95, C-96 | T1 |
| T3 (#62). Timeline | Cursor (moved from Grok Bot) | `cursor/office-timeline` | `ui/office/src/components/` (`Timeline`, `TimelinePanel`), `src/index.ts` | C-97, C-98 | T1 |
| T4 (#63). Agent panel | Grok Bot Coder (then `ui`) | `grokbot/feat-office-agent-panel` | `ui/office/src/components/` (`AgentPanel`), `src/index.ts` | C-99, C-100 | T1 |
| T5. The office in the app | Cursor (`ui`; Composer or Grok only) | `cursor/office-in-app` | `apps/desktop/` | C-101 | T1 to T4, 002, 003 T2 |
| T6. End-to-end office test | OpenCode (`tests` chain; Copilot skipped) | `opencode/e2e-office` | `tests/e2e/` | C-102 | T5 |

## Notes

- **Grok Bot gating.** Colmena Coder takes the oldest open `grokbot` issue, and an issue stays open until its PR is merged. So only T1 gets the `grokbot` label at first. The orchestrator adds the label to T2, T3 and T4 after T1 merges. Those three touch different files and can run on the same night or on following nights, in any order.
- **Module owner.** AGENTS.md names Cursor as the primary for `ui/office/`. T1 to T4 were written as closed, presentational tasks that Grok Bot can do overnight, as with spec 011; any of them can also go to Cursor when it is free, as the note below records. A reviewer should not flag these PRs as outside their module.
- **T1 starts from nothing:** `ui/office/` does not exist on `master` yet. T1 creates the folder and the whole package.
- **Moves to Cursor:** T1, T2 and T3 went to Cursor on 2026-12-22, because Cursor was free during the day and Grok Bot's queue was long. T4 stays with Grok Bot.
- If Grok Bot has no quota, the `ui` chain applies: Cursor with Composer or Grok.
- Each PR ends its description with a status line (AGENTS.md, definition of done) and, when it adds dependencies, commits the regenerated `pnpm-lock.yaml`.
- Every PR adds its exports to `src/index.ts` and its names to `c91_package_exports`. If two PRs conflict there, rebase on `master` and keep both.
- T5 is the only task that imports the contracts.
- OpenCode cannot push, so the orchestrator pushes `opencode/e2e-office`.
