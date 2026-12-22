# Feature 011: tasks

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1 (#ISSUE). Spec Kit reader | Grok Bot Coder (then `general_code`) | `grokbot/feat-spec-reader` | `spec/src/reader.rs`, `spec/tests/reader.rs`, `spec/tests/fixtures/reader/` | C-53 to C-56 | — |
| T2 (#ISSUE). Test scanner and linker | Grok Bot Coder (then `general_code`) | `grokbot/feat-spec-links` | `spec/src/links.rs`, `spec/tests/links.rs`, `spec/tests/fixtures/links/` | C-57 to C-60 | — |
| T3 (#ISSUE). Test results and traffic light | Grok Bot Coder (then `general_code`) | `grokbot/feat-spec-results` | `spec/src/results.rs`, `spec/tests/results.rs`, `spec/tests/fixtures/results/` | C-61 to C-64 | — |
| T4 (#ISSUE). `colmena-spec check` | Grok Bot Coder (then `general_code`) | `grokbot/feat-spec-check` | `spec/src/main.rs`, `spec/src/lib.rs` (cleanup), `spec/Cargo.toml` (only a `tempfile` dev-dependency), `docs/specs/manual-criteria.md`, `spec/tests/check.rs` | C-65, C-66 | T1, T2, T3 |
| T5. Spec panel in the UI (not written yet) | Cursor (`ui`) | — | `ui/office/` | — | 009 |

## Notes

- **Order:** Grok Bot's Colmena Coder does one task per night, and it takes the oldest open `grokbot` issue (`agents/grok-bot.md`). The issues are created in the order T1, T2, T3, T4, so they run on consecutive nights. T4 is last because it needs the other three.
- T1, T2 and T3 touch disjoint files, so if they ever run in parallel, for example on different agents, they do not conflict.
- Each PR touches only its own files, plus one line in `memory/status.md`. If two PRs conflict there, rebase on `master` and keep both lines.
- After T4 merges, the orchestrator adds `colmena-spec check` to CI.
