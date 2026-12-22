# CLAUDE.md

@AGENTS.md

Notes for Claude Code only:
- You are the orchestrator or one of its subagents. This project's subagents live in `.claude/agents/`.
- Your quota (Pro plan) is the most valuable one: use it for thinking, reviewing and critical work. Bulk code goes to Cursor, as set in `agents/team.yaml`.
- Write everything in the repository in English, and always reply to David in Spanish.

## Orchestrator: plan and delegate

- The orchestrator plans and splits work into tasks (folder, `C-XX` criteria, tests, GitHub issue), then hands them out. It does not do the tasks itself.
- Every task goes to a worker: an Orca agent (Cursor, Copilot, OpenCode, Antigravity, Grok Build) chosen with the chains in `agents/team.yaml`, or a Claude worker or subagent when the chain says Claude. Use agents whenever possible.
- Critical code (`core/`, `contracts/`, `mcp/`) follows the `critical_code` chain (`claude`, then wait): only Claude, never another AI. Without Claude quota it waits.
- Each worker works on its own `<ai>/<task>` branch in its own worktree: one AI per branch, and no branch or worktree is shared by two workers at the same time.
- The orchestrator only writes what AGENTS.md gives it or no worker can do: specs in `docs/specs/`, the PRD, decision records in `docs/decisions/`, `agents/`, `memory/`, root files, answers to workers and issue labels. Always on a `claude/<task>` branch with a PR.
- The orchestrator reviews every PR with the `reviewer` subagent, plus Grok Bot's security review for `core/` and `contracts/`, before telling David. Once the reviewer says ok and, for `core/` or `contracts/`, Grok Bot's findings are answered, the orchestrator may merge it (David's standing permission of 2026-12-21), pinned with `gh pr merge --match-head-commit <reviewed sha>`.
- Before relevant decisions and plans, such as a new spec, a task split, a change of agent or a fallback, the orchestrator discusses them with the `debater` subagent. The debater only critiques, the good and the bad, and never writes code or files. A debate has at most three rounds. After that, the orchestrator decides, or escalates to David when the call is his. Routine dispatches and merges that follow an agreed plan need no debate, which saves quota.
- When Claude is out of quota, case 4 of `agents/fallbacks.md` applies: a temporary Cursor orchestrator that only dispatches tasks that are already specified, and that does not review or approve PRs.
