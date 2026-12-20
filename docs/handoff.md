# Colmena: handoff

Summary of the decisions made so far, so any agent starts with full context. The full vision is in `docs/vision.md`; the rules for every AI are in `AGENTS.md`.

## How the work is organized

- **David** decides and reviews. He merges into `master`, and so may the Claude orchestrator once the reviewer says ok (see `AGENTS.md`).
- **Agustín** is David's single assistant bot in Orca (Grok). He does not code: he asks each project's orchestrator for status and passes on David's requests.
- **The orchestrator** is a fixed Claude session in this project's `master` worktree. It splits work into tasks and dispatches workers with Orca's orchestration.
- **Workers** are agent sessions, each on its own branch and worktree, chosen with the chains in `agents/team.yaml`.
- **Grok Bot** works overnight on GitHub (security, vulnerabilities, docs, PRs) and never merges.

## Closed decisions

- **Platform:** Tauri 2. Rust core (processes, terminals, git, event bus) and web UI (React and React Three Fiber).
- **OS:** Windows first; macOS and Linux later.
- **From scratch:** no code is copied from the Agent Atelier prototype; it is only a reference for ideas.
- **Two views:** a low-poly 3D world for the big picture (each floor a project, each room a worktree, each character an agent) and a 2D office for work (tasks, agent with chat/terminal/diff, communications, spec).
- **Agent connection:** hooks for Claude Code and ACP (Agent Client Protocol) for the rest (Grok Build, OpenCode, Gemini, Cursor, Copilot). Everything is translated into one event format.
- **Communication:** Colmena is the switchboard. Its own MCP server gives the orchestrator `delegate(agent, task, criteria)`, `ask(agent, message)` and `deliver(result)`. Every message is logged.
- **Specs:** Spec Kit format. Each criterion has an id (`C-07`) and a traffic light: green (linked test passes), yellow (in progress or no test), red (failing test or delivery without proof), grey (not started).
- **Isolation:** worktrees in v1; Docker containers on WSL2 in v2.
- **Windows specifics:** terminals via ConPTY, `core.longpaths` enabled in git and worktrees on a short path.
- **Language:** everything in the repository in English; agents talk to David in Spanish.

## v1 scope (see and launch)

- Tauri core with an event bus.
- Agents: Claude Code (hooks), Grok Build and OpenCode (ACP).
- Creating a task opens a worktree and starts the chosen agent.
- Simple 3D world and 2D office.
- Communications panel (order tree and timeline) with alerts: unanswered order, agent out of its folder, loop, delivery without tests.
- Spec panel with the criteria traffic light.

Out of v1: containers, creating custom agents, automatic quota-based fallback inside the app, branch view, deep tracing.

v1 gate: Colmena is used to keep building Colmena.

## First tasks, in order

1. Fill in `docs/prd/PRD.md` and `docs/specs/users/` from the vision, for David to approve.
2. Tauri 2 skeleton on Windows: empty window, Rust core and React + Vite frontend, compiling.
3. Define in `contracts/` the event format (agent, type, activity, text, task, branch, criterion, message, time) and the inter-agent message format.
4. Event bus in the core and a channel to the UI, with a demo mode that generates simulated events.
5. Worktree management from the core: create, list and delete, with short paths and `core.longpaths`.
6. First adapter: Claude Code hooks sending events to the core.
7. Minimal office view: agent list and event timeline. The 3D world comes later, once there is real data to draw.
