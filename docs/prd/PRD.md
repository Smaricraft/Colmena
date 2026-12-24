# Colmena PRD

- **Status:** Draft, waiting for David's approval
- **Version:** v1 ("see and launch")
- **Sources:** `docs/vision.md`, `docs/handoff.md`

## Problem

People who work with several AI coding agents at once cannot see what is going on. Each agent runs in its own terminal or chat, so it is hard to tell:

- who is working on what, and who is waiting;
- who gave which order to whom, and whether it was answered;
- whether the work actually meets the specification it was given.

The pieces exist separately. Orca runs agents in worktrees but shows little of what happens inside or between them. Animated agent maps show movement but little information and no way to act. Spec Kit defines what to build but does not check it live. No tool joins the three.

## Who it is for (see `docs/specs/users/`)

| Profile | Need | Main view |
| --- | --- | --- |
| **P1. Newcomer** | Understand at a glance what their agents are doing, without reading anything technical | 3D world |
| **P2. Multi-agent developer** | Launch tasks to several agents, talk to them, and see orders, waits and failures | 2D office |
| **P3. Lead or reviewer** | Know which acceptance criteria are met and with what evidence, before accepting work | Spec panel |

Full profiles: `docs/specs/users/profiles.md`. User stories: `docs/specs/users/stories.md`.

## v1 goals

1. **See:** every action and message of connected agents reaches one event bus and is shown in the UI as it happens.
2. **Launch:** creating a task opens a git worktree and starts the chosen agent in it.
3. **Coordinate:** orders between agents go through Colmena's MCP switchboard (`delegate`, `ask`, `deliver`), so they are logged and visible as a tree and a timeline, with alerts.
4. **Verify:** each acceptance criterion `C-XX` shows a live traffic light (green, yellow, red, grey) based on linked tests and deliveries.
5. **Run on Windows first:** Windows 10 and 11 (x64) are the reference platforms.

## Out of scope for v1

- Containers (Docker on WSL2): v2.
- Creating custom agents inside Colmena.
- Automatic fallback when an agent runs out of quota.
- Branch view and deep tracing.
- macOS and Linux builds (the code should not block them, but they are not tested).
- Cloud sync or any upload of file contents: everything stays on the user's computer.

## Features (one spec per feature in `docs/specs/`)

In build order. Specs so far: `001` to `016`; the rest are written as each one starts.

| Id | Feature | Spec | Stories |
| --- | --- | --- | --- |
| 001 | Tauri 2 skeleton on Windows | `docs/specs/001-tauri-skeleton/` | US-14 |
| 002 | Contracts v1: event and message formats | `docs/specs/002-contracts-v1/` | US-05, US-06 |
| 003 | Event bus, channel to the UI and demo mode | `docs/specs/003-event-bus/` | US-02, US-13 |
| 004 | Worktree management in the core | `docs/specs/004-worktrees/` | US-03 |
| 005 | Claude Code hooks adapter | `docs/specs/005-claude-hooks/` | US-02 |
| 006 | ACP adapters: Grok Build and OpenCode | `docs/specs/006-acp-adapters/` | US-02, US-04 |
| 007 | Create a task: worktree plus agent | `docs/specs/007-create-task/` | US-03 |
| 008 | MCP switchboard: `delegate`, `ask`, `deliver` | `docs/specs/008-mcp-switchboard/` | US-05, US-06 |
| 009 | 2D office: agents, timeline, agent panel | `docs/specs/009-office-2d/` | US-04, US-06 |
| 010 | Communications panel and alerts | `docs/specs/010-communications/` | US-07, US-08 |
| 011 | Spec panel and criteria traffic light | `docs/specs/011-spec-traffic-light/` | US-09, US-10, US-11 |
| 012 | Simple 3D world | `docs/specs/012-world-3d/` | US-01, US-12 |
| 013 | First-run assistant and reversible project connection | `docs/specs/013-first-run/` | US-15 |
| 014 | In-app terminal, agent chat and diff in the Agent panel | `docs/specs/014-terminal-chat-diff/` | US-04 |
| 015 | Preview with sample data (temporary) | `docs/specs/015-preview/` | — |
| 016 | MVP workspace: agents in in-app terminals (temporary) | `docs/specs/016-mvp-workspace/` | US-03, US-04 |

## How we will know it works

- **v1 gate:** Colmena is used to keep building Colmena. At least one full feature goes through the whole cycle inside Colmena, with no external terminal: spec, tasks, agents launched, orders visible, PRs with their criteria green. The in-app terminal of feature 014 is part of this gate.
- **Demo mode:** with no agent installed, the app shows simulated agents moving through the world and the office.
- **Visibility:** every hook or ACP event from a connected agent shows up in the UI with no noticeable delay (proposed target: under one second, to be fixed in spec 003).
- **Alerts:** each of the four alerts (unanswered order, out of lane, loop, delivery without tests) has an automated test that triggers it.
- **Privacy:** no file contents leave the computer; checked in review for every PR that adds network access.

## Open questions

Carried over from the vision:

- Does every v1 agent work over ACP on Windows, and does Tauri handle their terminals and worktrees well?
- Does Antigravity support ACP? If not, it runs as a plain terminal agent in v1.
- How many animated characters can a normal laptop handle? That sets the limit of visible agents.
- Which test project should Colmena use before it can build itself?
- Final name, checked against GitHub and software trademarks.
