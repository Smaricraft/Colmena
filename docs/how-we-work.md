# How we build Colmena: a team of AI agents, step by step

This document explains, in plain terms, how Colmena is being built. It is written for readers who are not on the project, such as a teacher or a new contributor, who want to understand the method without reading the code.

## 1. What Colmena is

Colmena ("beehive" in Spanish) is an open-source desktop app for working with several AI coding agents at once and **seeing** what each one is doing.

- The agents are Claude Code, Cursor, Grok Build, OpenCode and others.
- Today, each agent lives in its own terminal, and the human has to watch them all.
- Colmena gathers their activity in one place: a 2D "office" and later a 3D world, where each agent is a character that types, reads, plans or waits.

There is a twist: **Colmena is itself being built by a team of AI agents**, coordinated the same way Colmena will one day let its users coordinate theirs. Building the project is also a test of the idea.

## 2. The people and the agents

| Role | Who | What they do |
| --- | --- | --- |
| Product owner | David (human) | Decides what to build, approves the plan, gives permissions, and does what only a human can do: install software and sign in to accounts. |
| Orchestrator | Claude Code | Plans the work, writes the specifications, splits the work into tasks, hands each task to an agent, checks results and merges finished work. David has given it standing permission to merge, but only after the reviewer's ok; David can merge too. It writes no product code itself. |
| Workers | Claude, Cursor, OpenCode, Grok Build, Antigravity, Copilot | Each one takes one task, writes the code, docs or tests for it, and opens a pull request. |
| Reviewer | A Claude subagent | Reads every pull request, runs the checks, and answers "ok" or "needs changes". Nothing is merged without its ok. |
| Security reviewer | Grok Bot (overnight) | Gives a second, security-focused review to anything that touches the most sensitive code (`core/` and `contracts/`). |

Each kind of work has a **chain** of agents in `agents/team.yaml`. The first in the chain is the primary, and the rest are fallbacks. For example:
- critical code (the core, the contracts and the MCP server) goes **only** to Claude. If Claude is out of quota, the work waits;
- bulk code goes to Cursor first, then OpenCode;
- documentation goes to Antigravity first, then OpenCode.

## 3. The workflow, from idea to merged code

Every piece of work follows the same path.

```
 Idea ─► PRD ─► Spec with criteria ─► Tasks + issues ─► Worker on its own branch
                                                              │
     Merge ◄─ Security review (core/, contracts/) ◄─ Reviewer ◄─ Pull request + tests + CI
```

### Step 1: the PRD (what and for whom)

The product requirements document (PRD) in `docs/prd/` lists the features of version 1, the kinds of users, and the user stories ("As a developer, I want … so that …"). David approves it.

### Step 2: a specification per feature

Each feature gets a folder in `docs/specs/` with three files, following the **Spec Kit** format:

- `spec.md`: what the feature must do, written as **acceptance criteria** with ids like `C-26`. Each criterion is precise enough to test. For example: "A slow subscriber never slows the publisher. When its queue overflows, it gets one `Lagged` notice."
- `plan.md`: how to build it: files, libraries and technical choices.
- `tasks.md`: the feature split into tasks, each with an agent, a branch, a folder and its criteria.

Before any code is written, the reviewer reads the spec. In practice this catches most problems early. The worktree spec, for instance, went through a review round that added rules against path tricks and command injection, and the contracts and event bus specs each went through two.

### Step 3: tasks become GitHub issues

Each task becomes a GitHub issue labelled with the agent that will do it. The issue says:
- which folder the agent may touch;
- which criteria it must meet;
- which tests are expected;
- where the spec is.

With that, any agent can pick the task up with no earlier context.

### Step 4: one agent, one branch, one folder

- Each worker gets its **own git branch**, named `<agent>/<task>` (for example `cursor/bus-ui`), and its **own copy of the repository** (a git *worktree*). Two agents never work on the same branch at the same time, so they cannot overwrite each other.
- Each code module lives in **exactly one folder**, with one owning agent, so a review can check that "you only touched your own folder".
- `master`, the main branch, is protected: nobody pushes to it directly.

### Step 5: tests tied to the criteria

- Every criterion has at least one test whose name contains its id, for example `c27_throughput` for criterion C-27.
- Anyone can then go from a requirement to the test that proves it, and back.
- Agents run lint and tests locally before they open a pull request.

### Step 6: the pull request and continuous integration

- **The pull request:** the worker opens a pull request (PR) that says what changed, which criteria it meets, which tests prove them, what is still pending, and which issue it closes.
- **CI on Windows:** GitHub Actions builds the app on a clean Windows machine, then runs the formatter, the linter, all the tests, and an **end-to-end test** that opens the real app and checks what is on screen.

### Step 7: review, then merge

1. The reviewer subagent reads the PR, re-runs the checks, and answers "ok" or "needs changes" with concrete fixes.
2. If changes are needed, the orchestrator sends them back to the **same worker**, which fixes them on the same branch.
3. PRs that touch `core/` or `contracts/` also wait for Grok Bot's security review.
4. Only then does the orchestrator (or David) merge, with the exact commit the reviewer approved "pinned". If anyone pushed something after the review, the merge fails instead of letting unreviewed code in.

### Step 8: the board

The team runs its agents with **Orca**, an existing tool for managing AI agents in git worktrees. Orca has a workspace board with the columns *todo*, *in progress*, *in review* and *completed*. Every task has a card there, and the orchestrator moves it as the work advances, so David can see the whole process at a glance.

Orca lets you work with several agents, but it shows little of what each one is doing. A more visual, easier view of that is what Colmena itself wants to offer (see `docs/vision.md`).

## 4. Rules that keep it safe

- **Nobody commits to `master`**, not even the orchestrator. Even a one-line status note goes through a branch and a PR.
- **No skipping safety checks:** no `--no-verify`, no force-push, and nobody deletes someone else's branch.
- **No secrets in the repository:** an agent that sees one stops and reports it.
- **No surprise costs:** in Cursor, only the included models (Composer or Grok) are used, and nobody buys extra credits to keep going.
- **Running out of quota is normal.** The agent saves its work as a `wip:` commit, notes it in `memory/quotas.md`, and the orchestrator gives the task to the next agent in the chain.
- **Every decision is written down.** Technical decisions have their own record in `docs/decisions/`, with the context, the choice, the rejected alternatives and the consequences.

## 5. Memory: how the team remembers

AI agents do not remember past conversations, so the project keeps its memory in files:

- `memory/status.md`: one line per event, newest first. It records who did what, and when. Only the orchestrator writes it, copying each worker's status line from the PR description when it merges, so parallel PRs never conflict on it.
- `memory/quotas.md`: which agent is available and which has run out.
- `docs/handoff.md` and `docs/decisions/`: the reasons behind the big choices.

A new agent reads these files and the specs, and can work with no other context.

## 6. A real example: fixing the end-to-end test in CI

This example shows the method working on a real problem.

1. **The task.** Write a GitHub Actions workflow for Windows that runs every check, including the end-to-end test (spec 001, criteria C-11 and C-12).
2. **The problem.** The end-to-end test passed on David's computer, but failed in CI with `DevToolsActivePort file doesn't exist`. That message means the test driver could not connect to the app's built-in browser (WebView2).
3. **The diagnosis.** The orchestrator sent the problem back to the same worker, with a list of things to check: driver versions, user folders, sessions and the official examples. The worker added a diagnostics script that saves logs when the test fails.
4. **The cause.** The CI machine runs as administrator. Since a recent WebView2 version, an app running as administrator ignores the environment variable that the test driver uses to connect.
5. **The fix.** Set the same option through a Windows policy scoped to the Colmena executable only. The workflow changed; the tests and the app did not.
6. **The review.** The reviewer checked the workflow's security: read-only permissions, no secrets, no injection from PR titles, and a policy limited to one program. It suggested small hardening steps: pinning third-party actions to exact versions, keeping logs for 7 days, and not cancelling runs on `master`. Those went into a follow-up task, PR #32.
7. **The merge.** With CI green, the PR was merged.

## 7. What exists so far

| Step | Status |
| --- | --- |
| Project rules, agent team and fallback chains | Done |
| PRD, user profiles and user stories | Done |
| Decisions 0001 to 0004: local communication channel, generated contracts, event format, bus frames | Done |
| Specs 001 to 005: app skeleton, contracts, event bus, worktrees, Claude Code hooks (criteria C-01 to C-52) | Done |
| Desktop app skeleton (Tauri, Rust and React) with an end-to-end test | Done |
| Windows CI, including the end-to-end test | Done |
| Developer guide | Done |
| Event and message contracts, event bus, worktree manager | Built and reviewed, waiting for the security review |
| Seeing Claude Code's real activity in the app (spec 005) | Next |

## 8. Lessons learned

- **Specs before code pay off.** Most problems were found while reviewing the spec, when fixing them costs one paragraph instead of a rewrite.
- **Small tasks with clear borders work best.** One folder, a few criteria and one branch make the work easy to give out, to review and to hand over to another agent.
- **Always review, even AI work.** The reviewer regularly finds real issues: wrong values, security gaps and claims that do not match the code.
- **Stack only a little.** A task can build on another unmerged task, but never more than two deep. Otherwise one late review blocks everything behind it.
- **Some steps need a human.** Installing software, signing in to accounts and changing GitHub settings, such as the Dependabot security alerts, still need David.

## Glossary

- **Agent:** an AI program that can read and write code by itself, such as Claude Code or Cursor.
- **Orchestrator:** the agent that plans and hands out the work, instead of doing it.
- **Subagent:** a helper that an agent starts for one job, such as the reviewer.
- **PRD (product requirements document):** the list of what the product must do, and for whom.
- **Spec Kit:** a common format for feature specifications: `spec.md`, `plan.md` and `tasks.md`.
- **Lint:** an automatic check of code style and of common mistakes.
- **MCP (Model Context Protocol):** a standard way to give an AI agent extra tools. Colmena will use it so that agents can send each other orders through Colmena.
- **WebView2:** the browser engine, built into Windows, that draws the app's window.
- **Branch:** a separate line of work in git, which does not affect the main version until it is merged.
- **Worktree:** a second working copy of the same repository, so two agents can work on different branches at the same time.
- **Pull request (PR):** a request to merge a branch into `master`, with its description, checks and reviews.
- **CI (continuous integration):** a service that builds and tests every PR automatically on a clean machine.
- **End-to-end test:** a test that runs the whole app, the way a user would, and checks the result.
- **Acceptance criterion (`C-XX`):** one testable requirement of a feature.
- **Quota:** how much an agent may be used in a period, depending on its subscription.
