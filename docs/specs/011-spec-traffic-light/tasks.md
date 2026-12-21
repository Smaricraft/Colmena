# Feature 011: tasks

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1 (#ISSUE). Spec Kit reader | Grok Bot Coder (then `general_code`) | `grokbot/feat-spec-reader` | `spec/src/reader.rs`, `spec/tests/reader.rs`, `spec/tests/fixtures/reader/` | C-53 to C-56 | — |
| T2 (#ISSUE). Test scanner and linker | Grok Bot Coder (then `general_code`) | `grokbot/feat-spec-links` | `spec/src/links.rs`, `spec/tests/links.rs`, `spec/tests/fixtures/links/` | C-57 to C-60 | — |
| T3 (#ISSUE). Test results and traffic light | Grok Bot Coder (then `general_code`) | `grokbot/feat-spec-results` | `spec/src/results.rs`, `spec/tests/results.rs`, `spec/tests/fixtures/results/` | C-61 to C-64 | — |
| T4 (#ISSUE). `colmena-spec check` | Grok Bot Coder (then `general_code`) | `grokbot/feat-spec-check` | `spec/src/main.rs`, `spec/Cargo.toml` (bin entry), `docs/specs/manual-criteria.md`, `spec/tests/check.rs` | C-65, C-66 | T1, T2, T3 |
| T5. Spec panel in the UI | Cursor (`ui`) | — | `ui/office/` | not written yet | 009 |

## Notes

- T1, T2 and T3 touch disjoint files, so they can run on the same night with no conflicts.
- Each PR touches only its own files, plus one line in `memory/status.md`. If two PRs conflict there, rebase on `master` and keep both lines.
- After T4 merges, the orchestrator adds `colmena-spec check` to CI.
