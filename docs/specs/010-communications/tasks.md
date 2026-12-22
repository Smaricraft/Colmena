# Feature 010: tasks

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1 (#70). Messages with criteria, order tree and alerts | Grok Bot Coder (then `ui`) | `grokbot/feat-office-alerts-model` | `ui/office/src/model/types.ts` (one field), `src/model/orders.ts`, `src/model/alerts.ts`, their tests, existing tests and fixtures that build messages, `tests/c91.test.ts`, `src/index.ts` | C-119 to C-121 | 009 T1 |
| T2. Order tree, alerts panel and badge | Grok Bot Coder (then `ui`) | `grokbot/feat-office-alerts-ui` | `ui/office/src/components/OrderTree.tsx`, `AlertsPanel.tsx`, `AlertBadge.tsx`, their CSS and tests, `tests/c91.test.ts`, `src/index.ts` | C-122 to C-124 | T1 |
| T3. Communications and alerts in the app | Cursor (`ui`; Composer or Grok only) | `cursor/comms-in-app` | `apps/desktop/` | C-125 | T2, 009 T5, 011 T7 |
| T4. End-to-end order tree test | OpenCode (`tests` chain; Copilot skipped) | `opencode/e2e-comms` | `tests/e2e/` | C-126 | T3 |

## Notes

- **Grok Bot gating**, as in feature 009: T1 gets the `grokbot` label now; T2 after T1 merges.
- **Module owner.** AGENTS.md names Cursor as the primary for `ui/office/`. Giving T1 and T2 to Grok Bot is deliberate, as in feature 009.
- **The `criteria` field.** T1 adds `criteria: string[]` to `OfficeMessage`. If another open PR in `ui/office/` builds `OfficeMessage` values in its tests, it adds `criteria: []` after rebasing.
- **`SpecLight`.** If feature 011 T6 (`src/model/spec.ts`) is not merged when T1 starts, T1 defines the same union locally, and whichever task merges second switches to one shared definition.
- **Shared files.** Several open `ui/office/` PRs (009 T3 #62, 009 T4 #63, 011 T6 #65, and these) all add lines to `src/index.ts` and `tests/c91.test.ts`. The second PR to merge rebases on `master` and keeps both sets of exports.
- Each PR ends its description with a status line (AGENTS.md, definition of done).
- OpenCode cannot push, so the orchestrator pushes `opencode/e2e-comms`.
