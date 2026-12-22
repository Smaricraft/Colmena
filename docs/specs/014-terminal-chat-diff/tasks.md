# Feature 014: tasks

| Task (issue) | Primary agent (chain) | Branch | Folders | Criteria | Depends on |
| --- | --- | --- | --- | --- | --- |
| T1. Terminals in the core | Claude (`critical_code`) | `claude/core-pty` | `core/` (new `pty` and `process` modules), plus the re-export in `adapters/acp/` (C-138) | C-135 to C-139 | 003 T1, 004 |
| T2. Diff in the core | Claude (`critical_code`) | `claude/core-diff` | `core/` (worktrees module) | C-140, C-141 | 004 |
| T3. Claude Code command | Grok Build (`general_code`) | `grokbuild/claude-command` | `adapters/claude-hooks/launcher/` | C-142 | 007 T2 |
| T4. Terminal, chat and diff components | Grok Bot Coder (then `ui`) | `grokbot/feat-office-terminal-chat-diff` | `ui/office/src/components/TerminalView.tsx`, `ChatPanel.tsx`, `DiffView.tsx`, `src/model/diff.ts`, `AgentPanel.tsx` (slots only), their CSS and tests, `tests/c91.test.ts`, `src/index.ts`, `ui/office/package.json` (the `@xterm/xterm` and `@xterm/addon-fit` dependencies) | C-143 to C-146 | 009 T4 |
| T5a. Terminals in the app | Cursor (`ui`; Composer or Grok only) | `cursor/terminal-in-app` | `apps/desktop/` | C-147 to C-149 | T1, T3, T4, 007 T3 |
| T5b. Chat and diff in the app | Cursor (`ui`; Composer or Grok only) | `cursor/chat-diff-in-app` | `apps/desktop/` | C-150, C-151 | T2, T4, T5a, 006 T4 |
| T6. End-to-end terminal, chat and diff | OpenCode (`tests` chain; Copilot skipped by David's instruction of 2026-12-21) | `opencode/e2e-terminal` | `tests/e2e/` | C-152 | T5a, T5b |

## Notes

- **Grok Bot gating:** T4 gets the `grokbot` label once 009 T4 (#73) merges. If Cursor or Grok Build is free first, the orchestrator may move it, as it did for feature 009.
- **Security review:** T1 and T2 touch `core/`, so their PRs get the `security` label and Grok Bot's review. T1 also touches `adapters/acp/` for one re-export line, which the PR explains.
- **Order:** T1 and T3, then T5a (this closes the v1 gate's terminal). T2 and T5b follow. T4 runs in parallel with all of them.
- **Fake binaries:** T3 extends `colmena-fake-claude` (feature 007 C-85) so it prints a marker and echoes input, which T5a and T6 use. The core tests in T1 use their own test-only programs, built as crate test binaries.
- **Shared files:** `ui/office/src/index.ts` and `tests/c91.test.ts` are also edited by other open `ui/office/` PRs. The second PR to merge rebases and keeps both sets of exports.
- **Lockfile:** T4 adds the xterm packages and lists them in its PR. `pnpm-lock.yaml` is regenerated, never hand-merged.
- C-153 is manual. The orchestrator adds it to `docs/specs/manual-criteria.md` in place of C-90.
- Each PR ends its description with a status line (AGENTS.md, definition of done).
- OpenCode cannot push, so the orchestrator pushes `opencode/e2e-terminal`.
