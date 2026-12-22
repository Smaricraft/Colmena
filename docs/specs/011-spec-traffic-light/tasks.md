# Feature 011: tasks

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1 (#38). Spec Kit reader | Grok Bot Coder (then `general_code`) | `grokbot/feat-spec-reader` | `spec/src/reader.rs`, `spec/tests/reader.rs`, `spec/tests/fixtures/reader/` | C-53 to C-56 | — |
| T2 (#39). Test scanner and linker | Grok Bot Coder (then `general_code`) | `grokbot/feat-spec-links` | `spec/src/links.rs`, `spec/tests/links.rs`, `spec/tests/fixtures/links/` | C-57 to C-60 | — |
| T3 (#40). Test results and traffic light | Grok Bot Coder (then `general_code`) | `grokbot/feat-spec-results` | `spec/src/results.rs`, `spec/tests/results.rs`, `spec/tests/fixtures/results/` | C-61 to C-64 | — |
| T4 (#47). `colmena-spec check` | Grok Bot Coder (then `general_code`) | `grokbot/feat-spec-check` | `spec/src/main.rs`, `spec/src/lib.rs` (cleanup), `spec/Cargo.toml` (only a `tempfile` dev-dependency), `docs/specs/manual-criteria.md`, `spec/tests/check.rs` | C-65, C-66 | T1, T2, T3 |
| T5. One report for the command and the app | Grok Bot Coder (then `general_code`) | `grokbot/feat-spec-report` | `spec/src/report.rs`, `spec/src/main.rs`, `spec/src/lib.rs`, one function in `spec/src/results.rs`, `spec/tests/report.rs` | C-115 | T4 |
| T6. Spec panel component | Grok Bot Coder (then `ui`) | `grokbot/feat-spec-panel` | `ui/office/src/components/SpecPanel.tsx` and its test, `ui/office/src/model/spec.ts`, `src/index.ts` | C-116 | 009 T1 |
| T7. `spec_report` in the app | Cursor (`ui`; Composer or Grok only) | `cursor/spec-panel-in-app` | `apps/desktop/` | C-117 | T5, T6, 009 T5 |
| T8. End-to-end spec panel test | OpenCode (`tests` chain; Copilot skipped) | `opencode/e2e-spec-panel` | `tests/e2e/` | C-118 | T7 |

## Notes

- **Order:** Grok Bot's Colmena Coder does one task per night, and it takes the oldest open `grokbot` issue (`agents/grok-bot.md`). The issues are created in the order T1, T2, T3, T4, so they run on consecutive nights. T4 is last because it needs the other three.
- T1, T2 and T3 touch disjoint files, so if they ever run in parallel, for example on different agents, they do not conflict.
- Each PR touches only its own files, plus one line in `memory/status.md`. If two PRs conflict there, rebase on `master` and keep both lines.
- After T4 merges, the orchestrator adds `colmena-spec check` to CI.
- **T5 and T6 for Grok Bot:** T5 gets the `grokbot` label once T4 (#47) merges, and T6 once 009 T1 merges. T5 is the one task allowed to edit `main.rs`, `lib.rs` and `results.rs` after T4 (see the exception in the spec).
- `.colmena/` is in the root `.gitignore`, so results files are never committed.
