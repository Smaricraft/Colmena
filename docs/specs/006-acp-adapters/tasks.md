# Feature 006: tasks

Issues are created when feature 002 (contracts) is merged.

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1. ACP protocol client | Grok Build (then `general_code`: Cursor with Composer or Grok, then OpenCode, then the Claude developer subagent) | `grokbuild/acp-client` | `adapters/acp/`, plus a one-line root `members` entry | C-67 to C-70 | 002 |
| T2. Mapping, privacy, processes and fake agent | Grok Build (then `general_code`) | `grokbuild/acp-session` | `adapters/acp/` | C-71 to C-74 | T1 |
| T3. ACP in the app and minimal agent panel | Cursor (`ui`; Composer or Grok only) | `cursor/acp-in-app` | `apps/desktop/` | C-75, C-76, C-78 | T2, 003 T2 |
| T4. End-to-end ACP test | OpenCode (`tests` chain; Copilot skipped) | `opencode/e2e-acp` | `tests/e2e/` | C-77 | T3 |

## Notes

- T1 and T2 can go to the same agent one after the other. T2 can start on the mapping (C-71, C-72) using T1's wire types while T1's PR is in review.
- T1's and T2's PRs need the `security` label, Grok Bot's review and a Claude review of C-69, C-70 and C-72.
- C-78 is manual: add it to `docs/specs/manual-criteria.md` in the T3 PR. That file is the orchestrator's, so T3 asks for it in its issue and the orchestrator makes the change.
- OpenCode cannot push, so the orchestrator pushes `opencode/e2e-acp`.
