# Feature 003: tasks

Issues are created when feature 002 (#19) is merged.

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1. Core event bus and demo agents | Claude (`critical_code`) | `claude/event-bus` | `core/`, `contracts/` (`BusItem`, `BusFrame`, `validate_*`) | C-23 to C-28 | #19 |
| T2. Bus stream to the UI and debug list | Cursor (`ui`; Composer or Grok only) | `cursor/bus-ui` | `apps/desktop/`, `ui/shared/` | C-29 to C-31 | T1 |
| T3. End-to-end demo test | OpenCode (`tests` chain; Copilot skipped) | `opencode/e2e-demo` | `tests/e2e/` | C-32 | T2 |

## Notes

- T1 touches `core/` and `contracts/`, so its PR gets the `security` label and needs Grok Bot's review.
- T2 writes the two Tauri commands exactly as fixed in the spec, adds their permission files, and updates the C-08 allow-list exactly as C-29 says.
- T3 may extend the e2e runner to set `COLMENA_DEMO=1`. OpenCode cannot push, so the orchestrator pushes its branch.
- CI (`.github/workflows/ci.yml`) gains the `--release -- --ignored c27` step. Claude does it in T1's PR, as a root change.
