# Feature 005: tasks

Issues are created when feature 003 T1 is merged.

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1. IPC handshake contracts, core pipe server and safe client | Claude (`critical_code`) | `claude/ipc-server` | `contracts/`, `core/` (including `core/ipc-client/`), root `Cargo.toml` (member + `windows-sys`) | C-41 to C-45 | 002, 003 T1 |
| T2. `colmena-hook` binary. Split in two: T2a (#66), mapping, privacy and `print-settings` (C-46, C-47, C-50), stacked on #22; T2b, the hook mode and IPC (C-48, C-49), after T1 | Grok Build (then `general_code`: Cursor with Composer or Grok, then OpenCode, then the Claude developer subagent) | `grokbuild/claude-hooks` | `adapters/claude-hooks/`, plus a one-line root `members` entry | C-46 to C-50 | T1 |
| T3. Start the IPC server in the app | Cursor (`ui`; Composer or Grok only) | `cursor/ipc-in-app` | `apps/desktop/` | C-51 | T1, 003 T2 |
| T4. End-to-end hook test | OpenCode (`tests` chain; Copilot skipped) | `opencode/e2e-hooks` | `tests/e2e/` | C-52 | T2, T3 |

## Notes

- T2 and T3 can run in parallel once T1 is merged.
- T2 can start the mapping and privacy work (C-46, C-47) before T1 merges, because those need only the contracts. C-48 and C-49 need T1's `colmena-ipc-client` and `IpcServer`.
- T2's PR needs the `security` label, Grok Bot's review and a Claude review of C-47.
- The C-45 load test runs in the CI release step, next to C-27 (`--release -- --ignored`).
- OpenCode cannot push, so the orchestrator pushes `opencode/e2e-hooks`.
