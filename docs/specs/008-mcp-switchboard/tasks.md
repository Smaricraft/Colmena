# Feature 008: tasks

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1. Switchboard wire types | Claude (`critical_code`) | `claude/contracts-switchboard` | `contracts/` | C-154 | 002 (#22) |
| T2. Core switchboard and client calls | Claude (`critical_code`) | `claude/core-switchboard` | `core/` (switchboard module, IPC server), `core/ipc-client/` | C-155 to C-162 | T1, 003 T1, 005 T1 |
| T3. `colmena-mcp` | Claude (`critical_code`) | `claude/mcp-server` | `mcp/` | C-163, C-164 | T1, T2 (C-155) |
| T4. Launcher and ACP client | Grok Build (`general_code`) | `grokbuild/agents-get-mcp` | `adapters/acp/`, `adapters/claude-hooks/launcher/` | C-165 | 006 T1, 007 T2, 014 T3 |
| T5. Switchboard in the app | Cursor (`ui`; Composer or Grok only) | `cursor/switchboard-in-app` | `apps/desktop/` | C-166, C-167 | T2, T3, T4, 006 T4, 007 T3, 010 T3 |
| T6. End-to-end delegate and deliver | OpenCode (`tests` chain; Copilot skipped by David's instruction of 2026-12-21) | `opencode/e2e-switchboard` | `tests/e2e/` | C-168 | T5 |

## Notes

- **Security review:** T1, T2 and T3 are critical code. T1 and T2 touch `contracts/` and `core/`, so they get the `security` label and Grok Bot's review. T3 gets it too, because it parses untrusted JSON-RPC.
- **Workspace:** T3 adds `mcp` to the root `Cargo.toml` members. That is a root file, so the orchestrator makes the change on a `claude/` branch (or the Claude worker on T3 does it, since it is Claude).
- **Order:** T1, then T2 and T3 (T3 can start once C-155 is in T2's branch), then T4, T5 and T6.
- **No issue for the spec itself:** the spec PR is orchestrator work. Each task gets its own issue when it becomes ready.
- **Spec 012 amendment:** the spec PR also renames C-107's room groups to `room-<index>-<label>`, to match PR #86.
- C-169 is manual. The orchestrator adds it to `docs/specs/manual-criteria.md`.
- Each PR ends its description with a status line (AGENTS.md, definition of done).
- OpenCode cannot push, so the orchestrator pushes `opencode/e2e-switchboard`.
