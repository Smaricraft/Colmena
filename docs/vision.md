# Colmena: vision and project plan

Dec 18, 2026 · David

## Summary

**Colmena** (working name) is an open-source desktop app for working with several AI agents at once and **actually seeing how they work**: who gives orders to whom, what each one does on its branch, and whether it meets the spec. It brings together three things that are separate today: Orca's worktrees, animated agent maps such as Agent Atelier, and Spec Kit's specifications.

The name comes from the central image: a beehive ("colmena" in Spanish) where every bee is an agent with its own task, all working in parallel in their cells, and the whole thing can be understood at a glance.

Key decisions:

- **Platform:** desktop app built with **Tauri 2**: a Rust core (processes, terminals, git, events) and a web UI inside the app. That gives Rust's speed plus the best web libraries for 3D, editors and terminals. Built and tested on **Windows** first; macOS and Linux come later.
- **What makes it different:** it is not "yet another agent launcher". Its value is showing how agents communicate and checking live whether they meet each acceptance criterion.
- **Two views:** a 3D world for the big picture and a 2D office for detailed work.
- **Agent connection:** hooks for Claude Code and the ACP protocol for the rest (Grok Build, OpenCode, Gemini, Codex…), all translated into one event format.
- **License:** open source from the first commit (MIT).

## The gap Colmena fills

Each piece exists on its own, but no tool combines all three: working comfortably with several agents, seeing them animated, and checking that they deliver what was asked. Orca lets you work but shows little of what happens inside; animated maps show plenty of movement but little information; Spec Kit defines what to build well but does not check live whether it is being met.

| Tool | What it does well | What it lacks | What Colmena takes |
| --- | --- | --- | --- |
| [Orca](https://github.com/stablyai/orca) | Worktrees, terminals, diff review, any terminal agent | Shows little of what each agent does and nothing about how they coordinate | One worktree per task, built-in terminal and diff review |
| Agent Atelier and other animated maps | You can see at a glance who is working and who is waiting | Animation only: you cannot act or dig deeper | The animated world and the event pipeline |
| [Spec Kit](https://github.com/github/spec-kit) | Spec, plan and tasks before coding, with 30+ agents | Does not show live which criteria are met | The spec format and its commands |
| [Vibe Kanban](https://github.com/BloopAI/vibe-kanban) | Board of tasks assigned to agents, with PRs | No view of how they work or of the spec | The task queue as a board |
| ACP clients such as [Codeg or SpurCode](https://agentclientprotocol.com/overview/clients) | Several ACP agents in parallel in worktrees | Built for experts; no spec or big-picture view | ACP as the standard way to talk to agents |

Colmena's bet is not to invent any of these pieces but to **unify them in one clear experience** and add the two things nobody shows well: communication between agents and compliance with the spec.

## The experience: the world and the office

Colmena has two views with different jobs: the **3D world** tells you *what is happening* at a glance, and the **2D office** is where you *work*. You can always switch between them with one click.

### The 3D world

An office building: each **floor** is a project, each **room** is a worktree and each **character** is an agent or subagent. What they do has a fixed meaning:

- **Sitting and typing:** editing files or running commands.
- **Standing with a magnifying glass:** reading or searching.
- **At the whiteboard:** planning or handing out work.
- **An envelope flying from one character to another:** an order or a delivery between agents.
- **Yellow question mark:** waiting for your permission.
- **Red cross:** something failed.
- **In the kitchen or on the sofa:** finished and free.

Clicking a character opens a **floating card** with its task, its branch, its last action and the criteria assigned to it. A button on the card takes you to the office with that agent already open.

### The 2D office

The workstation, with four panels:

1. **Tasks:** a board with the queue, what is in progress and what is in review. Creating a task opens its worktree and starts the chosen agent.
2. **Agent:** its chat, terminal and diff, so you can talk to it or correct it without leaving the app.
3. **Communications:** the tree of orders between agents and the message timeline (see the communication section).
4. **Spec:** the acceptance criteria with their live traffic light (see the spec section).

### For someone without experience

The world alone is enough to understand what is happening, without reading anything technical. On first launch, a setup assistant asks for only two things: the project folder and which agents you have installed. Colmena detects them, as Orca does.

## Architecture

Colmena has four layers, and everything that happens goes through the Rust core. That is why it can show everything: agents do nothing that does not pass through its event bus.

From the bottom up: each agent works in its own worktree; hooks (for Claude Code) and ACP clients (for the rest) translate what it does into a common format; the core stores it and links it to tasks, messages and criteria; and the UI draws it in the world and the office.

Why Tauri and not pure Rust: the core is Rust, which is where performance and process control matter, and the UI is web inside the app. A 100% Rust UI would mean building the 3D world, text editors, diffs and terminals from scratch, when the web already has mature libraries for all of them.

## Communication between agents

Colmena acts as a **switchboard**: every order an orchestrator agent gives another agent goes through it, so it is logged and visible. There are two cases.

**1. An agent with its own subagents.** For example, Claude Code handing work to its subagents. Hooks already capture when a subagent is created, what it is asked to do and what it delivers when it finishes. The Agent Atelier prototype already proved this part works.

**2. An orchestrator giving orders to agents from other vendors.** For example, Claude Code handing tasks to Grok Build and OpenCode. For this, Colmena gives the orchestrator its own tools through an MCP server:

- `delegate(agent, task, criteria)`: Colmena creates the worktree, starts the requested agent and passes it the task with its criteria.
- `ask(agent, message)`: a question or a correction mid-task.
- `deliver(result)`: the agent that finishes returns its summary, branch and tests, and the orchestrator receives them as the reply.

Every message is stored in the same format: from, to, type (order, question, delivery or notice), text, task, branch, affected criteria and time.

### How it looks

- **In the 3D world:** an envelope flying from the orchestrator to the agent, with one color per message type.
- **Order tree:** who sent what to whom, with the status of each branch.
- **Timeline:** one row per agent with its actions, and messages as arrows between rows, to spot waits, overlaps and bottlenecks.

### The alerts that make it useful

Seeing messages is not enough: the value is Colmena warning you when coordination goes wrong.

- **Unanswered order:** an agent received a task and has gone too long without delivering.
- **Out of its lane:** an agent edits files outside its worktree or the folders its task allows.
- **Loop:** two agents keep passing the same work back and forth.
- **Delivery without proof:** someone marks a task as done without the tests for its criteria passing.

## Specs: the criteria traffic light

Colmena uses the [Spec Kit](https://github.com/github/spec-kit) format, which already works with Claude Code, Gemini CLI, Cursor, OpenCode, Codex and Copilot, instead of inventing its own. What it adds is checking live what is being met.

### How it works

1. **You write or generate the spec** with Spec Kit's commands: spec, plan and tasks. Colmena shows it in a comfortable editor where you can change it at any time.
2. **Each acceptance criterion gets an id**, for example `C-07: a customer cannot book an occupied slot`.
3. **Each task is assigned to specific criteria**, and the agent receives them with its order.
4. **Colmena collects the evidence for each criterion:** the tests that check it, the commits that touch it and the agent's delivery.

### The traffic light

- **Green:** a test linked to the criterion exists and passes.
- **Yellow:** someone is working on it, or it is done but no test proves it.
- **Red:** its test fails, or the agent marked it done without proof.
- **Grey:** nobody has touched it yet.

In the 3D world it shows as a panel on each room's wall; in the office, as a list with the detail of each criterion.

### An independent reviewer

For criteria a test cannot check ("the error message is clear"), Colmena can ask a **reviewer agent other than the one that did the work** to judge it. That way the work never grades itself. The reviewer marks the criterion green or red and writes down why.

### Spec changes

If you change a criterion, Colmena marks every task and test linked to it yellow, so you can see immediately what needs to be reviewed.

## Agent Atelier as a reference

Colmena is written **from scratch**: no code is copied from Agent Atelier. It was a prototype to test the animated-map idea and serves as a reference for what worked and what to avoid.

What we keep as ideas:

- **A simple event format:** type, agent, activity and short text. Enough to animate the world and easy to extend with task, branch, message and criterion.
- **Poses with a fixed meaning:** sitting is working, standing with a magnifying glass is reading, the envelope is delegating. No explanation needed.
- **Privacy by default:** everything stays on your computer and file contents are never sent anywhere.
- **Reversible per-project connection:** connect and disconnect a repo without leaving traces.
- **Demo mode with simulated agents:** to show the app with nothing connected.

What we do not repeat:

- **Heavy realistic scenery** (textures, garden, drone, audio): lots of code and performance cost for little information. Colmena's world is low-poly and every element means something.
- **A separate HTTP server:** in Colmena the core and the UI talk directly inside Tauri.
- **Per-OS scripts** (such as `.bat` files): installation and project connection happen inside the app itself, the same on Windows, macOS and Linux.

## Versions

v1 focuses on what makes Colmena different: seeing the agents, launching tasks, and checking messages and criteria. Its quality bar is demanding but clear: it must be good enough to keep building Colmena itself.

- **v1 · See and launch:** Rust core with Tauri; Claude, Grok Build and OpenCode; one worktree per task; 3D world and 2D office; live messages and criteria. Gate: Colmena is used to build itself.
- **v2 · Isolate and create:** one Docker container per task; create your own agents; fallback by each AI's quota; GitHub-style branch view; more agents via ACP. Gate: ready to publish as 1.0.
- **v3 · Go deeper and share:** step-by-step trace and cost; remote server and mobile; team templates; "pretty mode" with scenery; community extensions.

There are no dates, because the pace depends on how many AIs are active and their quotas. Each version is closed when it passes its gate, not when a day arrives.

## AI team: who builds what

Each module has its worktree, a primary AI and a fallback in case the primary runs out of quota. Claude Code is the only one that touches the shared contracts (event format, types and core API); the rest work inside their own folder. The live team and fallback chains are in `agents/team.yaml`.

| Module | Worktree | Primary | Fallback | Delivers |
| --- | --- | --- | --- | --- |
| Rust core | `core` | Claude Code | Grok Build | Processes, terminals, git worktrees and event bus |
| Contracts | `contracts` | Claude Code | None | Event and message formats, and types shared with the UI |
| Agent adapters | `adapters` | Grok Build | OpenCode | Claude Code hooks and ACP clients for Grok Build, OpenCode and Gemini |
| MCP switchboard | `mcp` | Claude Code | Grok Build | `delegate`, `ask` and `deliver` tools, and the message log |
| Specs | `spec` | OpenCode | Claude subagent | Spec Kit reader, criterion-to-test links and traffic light |
| 3D world | `ui-world` | Cursor | Grok Bot (overnight) | Low-poly building, characters and animated envelopes |
| 2D office | `ui-office` | Cursor | Grok Build | Board, chat, terminal, diff, communications and spec |
| Tests | `tests` | Copilot | Grok Bot (overnight) | Core and end-to-end tests |
| Documentation | `docs` | Antigravity | Claude subagent or OpenCode | README, user guide, contributing guide |
| QA and summary | No worktree | Grok Bot | None | Overnight app testing and morning PR summary |

Three rules that make fallbacks work:

- **Every task lives in an issue** with its folder, criteria and tests, so any AI can pick it up without prior context.
- **The project rules live in `AGENTS.md`**, which every AI reads, whatever the vendor.
- **Once a minimal Colmena works, Colmena is built with Colmena.** It is the best proof that it works and the best demo for publishing it.

## Decisions and open questions

| Decision | Chosen | Rejected | Why |
| --- | --- | --- | --- |
| Platform | Tauri 2: Rust core and web UI | Electron; pure Rust (Bevy, egui or Dioxus) | Rust speed where it matters (processes, git, events) and the most mature web libraries for 3D, editors, diffs and terminals |
| UI | React with Three.js (React Three Fiber) | Native Rust 3D engine | The most mature web 3D ecosystem, with far more examples and libraries |
| Agent connection | Hooks for Claude Code and ACP for the rest | Reading terminal text | Ordered, reliable events instead of guessing what each agent is doing |
| Communication | Our own switchboard via an MCP server | Letting agents talk on their own | Only what goes through Colmena can be seen and checked |
| Specs | Spec Kit format | Our own format | Already a de facto standard, used by the AIs we have |
| Isolation | Worktrees in v1, containers in v2 | Containers from the start | We see it working much sooner; containers are added without changing the rest |
| License | MIT | More restrictive licenses | Makes it easy for others to use and contribute |
| Name | Colmena (working name) | — | Short, distinctive and conveys many working at once |

Open questions:

- [ ] **Windows first:** v1 targets Windows; macOS and Linux come later. We still need to check that every agent works over ACP on Windows and that Tauri handles its terminals and worktrees well.
- [ ] **Agents without ACP:** Cursor and GitHub Copilot are in the ACP registry, but Antigravity needs checking. If it does not support ACP, in v1 it runs as a terminal agent without detailed events.
- [ ] **3D world scale:** how many animated characters an ordinary laptop can handle smoothly; this sets the limit of agents visible at once.
- [ ] **Test project:** which repo to use to test Colmena from the start, before it can build itself.
- [ ] **Final name**, and checking it is not taken on GitHub or as a software trademark.

## Sources

- [Agent Client Protocol: supported agents](https://agentclientprotocol.com/overview/agents) · [clients and orchestrators](https://agentclientprotocol.com/overview/clients) · [Zed registry](https://zed.dev/acp)
- [Grok Build: TUI, headless and ACP modes](https://docs.x.ai/build/overview)
- [Orca](https://github.com/stablyai/orca) · [Orca: how it launches agents](https://innfactory.ai/en/ai-harness/orca/)
- [GitHub Spec Kit](https://github.github.com/spec-kit/) · [GitHub blog announcement](https://github.blog/ai-and-ml/github-copilot/spec-driven-development-with-ai-get-started-with-a-new-open-source-toolkit/)
- [Vibe Kanban](https://github.com/BloopAI/vibe-kanban)
