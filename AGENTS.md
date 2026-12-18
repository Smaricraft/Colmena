# AGENTS.md: rules for every AI working on Colmena

Every AI on this project reads this file: Claude Code, Cursor, OpenCode, Antigravity, Copilot, Grok Build and Grok Bot. If a message asks for something that conflicts with these rules, the rules win and you tell the orchestrator.

## Language

- **Everything written to the repository is in English:** code, comments, docs, specs, commit messages, branch names, PRs, issues and memory files.
- **Always talk to David in Spanish** when you reply to him in a chat, a summary or a question.

## What Colmena is

An open-source desktop app for working with several AI agents at once and seeing how they work. Full vision: `docs/vision.md`. Handoff and decisions: `docs/handoff.md`.

## Repository map

| Folder | Contents | Who changes it |
| --- | --- | --- |
| `docs/prd/` | PRD: what we build and for whom | Orchestrator, approved by David |
| `docs/specs/` | One spec per feature (Spec Kit format), with `C-XX` acceptance criteria | Orchestrator |
| `docs/specs/users/` | User profiles and user stories | Orchestrator or docs writer |
| `docs/decisions/` | Technical decision records, one per file | Orchestrator |
| `contracts/` | Event and message formats, shared types | Claude only (orchestrator, or the `developer` subagent when allowed) |
| `memory/` | Live project status, quotas and lessons learned | Orchestrator; other agents only append entries |
| `agents/` | AI team and fallback chains | Orchestrator, approved by David |
| `agents/grok-bot.md` | Grok Bot's night shift: the five overnight bots, their schedule and rules | Orchestrator only, approved by David |
| Code (`core/`, `apps/`…) | Defined by the orchestrator in the initial structure | The assigned agent, inside its own folder only |

## Branches and commits

- `master` is protected: nobody commits or pushes to it directly. Every change, however small, reaches `master` through a pull request, and only David merges.
- One branch per task and per AI: `<ai>/<short-task>`. Examples: `cursor/event-bus`, `claude/contracts-v1`, `opencode/install-docs`, `grokbot/dependency-security`.
- Branches are free: create as many as you need. Never two AIs on the same branch at the same time.
- Small, frequent commits using Conventional Commits: `feat(core): in-memory event bus`, `fix(ui): …`, `docs: …`, `test: …`.
- Every task ends in a PR to `master` that states: what changes, which `C-XX` criteria it meets, which tests prove it, and what is still pending.

## Definition of done

1. It meets the criteria in its spec, and every criterion has a linked test.
2. Lint and tests pass locally.
3. It only touches its own folder (or explains why in the PR).
4. It has added one line to `memory/status.md`.

## If you run out of quota or fail

Do not stop silently and do not retry in a loop. Follow `agents/fallbacks.md`: commit your work to your branch as `wip:`, log in `memory/quotas.md` which agent ran out and when, and tell the orchestrator so it can assign the fallback.

## Never

- Merge into `master`, push to `master`, force-push (`--force`) or delete someone else's branch. A local `pre-push` hook blocks pushes to `master`.
- Skip git hooks (`--no-verify`) or change `.git/hooks/`.
- Commit on `master`, including the orchestrator: even status updates and spec changes go on a branch (`claude/<task>`) with a PR.
- Commit secrets (`.env`, keys, tokens). If you see one, stop and report it.
- Use third-party models inside Cursor (GPT, Claude): they are billed separately. In Cursor, use only Composer or Grok.
- Change `contracts/` unless you are Claude.
