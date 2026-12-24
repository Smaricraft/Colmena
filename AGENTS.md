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
| Code | One folder per module, see "Code modules" below | The module's assigned agent, inside that folder only |
| Repository root | Workspace manifests and project-wide config | Claude only, see "Root files and lockfiles" |

## Code modules

Each module lives in exactly one folder, so "only touch your own folder" can be checked on every PR. The primary agent comes from `docs/vision.md`; fallbacks follow the named chain in `agents/team.yaml`. Where the vision's module table disagrees with this file or `agents/team.yaml`, these two win.

| Module | Folder | Contents | Primary | Chain |
| --- | --- | --- | --- | --- |
| Contracts | `contracts/` | Rust crate `colmena-contracts` (source of truth), generated TypeScript in `contracts/generated/ts/` and JSON Schema in `contracts/schema/` (see decision 0002) | Claude | `critical_code` |
| Core | `core/` | Rust crate `colmena-core`: event bus, processes and PTYs (ConPTY), git worktrees, event storage, local IPC channel (see decision 0001) | Claude | `critical_code` |
| Claude Code hooks | `adapters/claude-hooks/` | `colmena-hook` binary that Claude Code runs on each hook and that forwards the event to the core | Grok Build | `general_code` |
| ACP adapters | `adapters/acp/` | ACP client for Grok Build, OpenCode and Gemini | Grok Build | `general_code` |
| MCP switchboard | `mcp/` | `colmena-mcp` stdio binary with `delegate`, `ask` and `deliver` | Claude | `critical_code` |
| Specs | `spec/` | Rust crate `colmena-spec`: Spec Kit reader, criterion-to-test links, traffic light | OpenCode | `general_code` |
| Desktop app | `apps/desktop/` | Tauri app: `src-tauri/` wires the crates together (kept thin), `src/` is the React + Vite shell | Cursor | `general_code` |
| Shared UI | `ui/shared/` | Store, event client, base components | Cursor | `ui` |
| 2D office | `ui/office/` | Board, chat, terminal, diff, communications and spec panels | Cursor | `ui` |
| 3D world | `ui/world/` | Low-poly building, characters and envelopes (React Three Fiber) | Cursor | `ui` |
| End-to-end tests | `tests/e2e/` | Tests that drive the whole app | Copilot | `tests` |
| Docs | `docs/` (except `prd/`, `specs/`, `decisions/`) | README, user guide, contributor guide | Antigravity | `docs` |

## Root files and lockfiles

- **Root files are Claude-only:** `Cargo.toml`, `package.json`, `pnpm-workspace.yaml`, `rust-toolchain.toml`, `.gitignore`, `AGENTS.md`, `CLAUDE.md` and any other file at the repository root. If you need a change there (for example a workspace entry for a new crate or package), say so in your issue and the orchestrator makes it on a `claude/` branch.
- **Lockfiles are the exception:** any agent may change `Cargo.lock` or `pnpm-lock.yaml` when it adds, removes or updates a dependency of its own module. The PR must list each dependency change and why it is needed.
- **Never hand-merge a lockfile conflict:** rebase on `master` and regenerate it with `cargo` or `pnpm`.

## Tests

- **Unit and integration tests are written by the module's author**, inside the module: `#[cfg(test)]` modules and the crate's `tests/` folder in Rust, files next to the source in TypeScript.
- **Copilot owns `tests/e2e/`.** It only adds tests inside another module when its issue says so explicitly.
- Every `C-XX` criterion has at least one test whose name or doc comment contains its id (for example `c07_cannot_book_taken_slot`).

## Commands

Commands run in PowerShell on Windows, from the repository root. CI (`.github/workflows/ci.yml`) runs them in this order:

```powershell
pnpm install --frozen-lockfile
pnpm --filter @colmena/desktop build
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm lint
pnpm test
pnpm --filter @colmena/desktop tauri build --no-bundle
cargo install tauri-driver --locked
pnpm --filter @colmena/e2e test:e2e
```

- `cargo install tauri-driver --locked` is a one-time setup for the e2e test; the e2e script downloads the Edge WebDriver that matches the installed WebView2 (see `tests/e2e/README.md`).
- Run the e2e test from a non-elevated shell. From an elevated one (as on GitHub runners), WebView2 Runtime 150 and later ignore the remote debugging switch that msedgedriver sends; CI sets the HKLM policy `SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments` for `colmena-desktop.exe` instead.
- `cargo build --workspace` builds every crate without the Tauri bundle step.
- `pnpm --filter @colmena/desktop tauri dev` starts the app in development mode.
- `cargo run -p colmena-contracts --example export_ts` regenerates the TypeScript contract types in `contracts/generated/ts/`; `cargo test --workspace` fails if they are out of date.

## Tasks and issues

- **The Spec Kit `tasks.md` of each feature is the plan.** It lives in `docs/specs/<feature>/`.
- **Every task the orchestrator hands out becomes a GitHub issue** labelled with the AI that does it (`claude`, `cursor`, `copilot`, `opencode`, `antigravity`, `grokbuild`, `grokbot`). The issue states the folder, the `C-XX` criteria, the tests expected and a link to the spec, so any AI can pick it up with no prior context.
- **The PR closes its issue** with `Closes #N` in the description.
- On a fallback, the orchestrator moves the issue's AI label to the new agent and the `blocked` label is used when no agent in the chain has quota.

## Pull request review

- **Every PR** is reviewed by `claude/reviewer` before it reaches David.
- **PRs that touch `core/` or `contracts/`** also need a second, security-focused review by Grok Bot. The PR gets the `security` label, and it is not "ready" until Grok Bot's findings are answered.

## Branches and commits

- `master` is protected: nobody commits or pushes to it directly. Every change, however small, reaches `master` through a pull request. David merges, and so may the Claude orchestrator (never the temporary Cursor orchestrator from `agents/fallbacks.md` case 4), but only after the `reviewer` subagent says ok (plus Grok Bot's security review for `core/` and `contracts/`), by David's standing permission of 2026-12-21.
- One branch per task and per AI: `<ai>/<short-task>`. Examples: `cursor/event-bus`, `claude/contracts-v1`, `opencode/install-docs`, `grokbot/dependency-security`.
- Branches are free: create as many as you need. Never two AIs on the same branch at the same time.
- Small, frequent commits using Conventional Commits: `feat(core): in-memory event bus`, `fix(ui): …`, `docs: …`, `test: …`.
- Every task ends in a PR to `master` that states: what changes, which `C-XX` criteria it meets, which tests prove it, what is still pending, `Closes #N` for its issue, and a final "Status line" (see "Definition of done").

## Definition of done

1. It meets the criteria in its spec, and every criterion has a linked test.
2. Lint and tests pass locally.
3. It only touches its own folder (or explains why in the PR).
4. Its PR description ends with a **Status line**: one sentence on what was done, for `memory/status.md`. Workers do not edit `memory/status.md` themselves; the orchestrator copies the line there when it merges. This keeps parallel PRs from conflicting on that file.

## If you run out of quota or fail

Do not stop silently and do not retry in a loop. Follow `agents/fallbacks.md`: commit your work to your branch as `wip:`, log in `memory/quotas.md` which agent ran out and when, and tell the orchestrator so it can assign the fallback.

## Never

- Merge into `master` (unless you are the Claude orchestrator with the reviewer's ok and, for `core/` or `contracts/`, Grok Bot's findings answered), push to `master`, force-push (`--force`) or delete someone else's branch. A local `pre-push` hook blocks pushes to `master`.
- Skip git hooks (`--no-verify`) or change `.git/hooks/`.
- Commit on `master`, including the orchestrator: even status updates and spec changes go on a branch (`claude/<task>`) with a PR.
- Commit secrets (`.env`, keys, tokens). If you see one, stop and report it.
- Use third-party models inside Cursor (GPT, Claude): they are billed separately. In Cursor, use only Composer or Grok.
- Change `contracts/` unless you are Claude.
