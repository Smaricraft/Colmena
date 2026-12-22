# Feature 006: tasks

Issues are created when feature 002 (contracts) is merged.

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1. ACP protocol client | Grok Build (then `general_code`, skipping Cursor on a quota failure) | `grokbuild/acp-client` | `adapters/acp/`, plus a one-line root `members` entry | C-67 to C-70 | 002 |
| T2. Mapping to events and privacy | Grok Build (then `general_code`) | `grokbuild/acp-mapping` | `adapters/acp/` | C-71, C-72 | T1 |
| T3. Processes, fake agent and recordings | Grok Build (then `general_code`) | `grokbuild/acp-process` | `adapters/acp/` | C-73, C-74 | T1, T2 |
| T4. ACP in the app and minimal agent panel | Cursor (`ui`; Composer or Grok only) | `cursor/acp-in-app` | `apps/desktop/` | C-75, C-76, C-78 | T3, 003 T2 |
| T5. End-to-end ACP test | OpenCode (`tests` chain; Copilot skipped) | `opencode/e2e-acp` | `tests/e2e/` | C-77 | T4 |

## Notes

- T2 can start once T1's wire types are merged. It has pure functions only and needs no processes.
- Every PR for T1 to T3 needs the `security` label, Grok Bot's review and a Claude review of C-69, C-70, C-72 and C-73.
- T1 declares the empty features `fake-agent` and `fake-profile`. After T1 merges, the orchestrator adds the CI step for the process tests, so T3's PR runs them. The reviewer also runs `cargo test -p colmena-acp --features fake-agent,fake-profile` locally.
- After T5 is merged, the orchestrator adds the e2e build flags. Both changes are listed in `plan.md`.
- C-78 is manual. The orchestrator adds it to `docs/specs/manual-criteria.md`, which is created by feature 011 T4.
- OpenCode cannot push, so the orchestrator pushes `opencode/e2e-acp`.
