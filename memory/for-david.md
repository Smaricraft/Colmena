# For David: decisions and open questions

This is the orchestrator's decision log for David. It holds only non-sensitive questions and decisions: never the contents of a security finding. Newest first. Each item has a status (**open** or **answered**), a date and the PR or issue it refers to.

## Open

### Q-04: Colmena Security's review of the core and contracts PRs (open, 2026-12-22)

- **Refers to:** #22 (contracts v1), #28 (event bus), #30 (worktree manager).
- **Question:** please confirm Colmena Security's review state for each PR at the head commit that will be merged.
- **Heads to check** (posted on each PR on 2026-12-22):
  - #22 at `b5381f7`;
  - #28 at `d667341`;
  - #30 at `79a42d5`.

  For each, `contracts/` and `core/` are identical to the reviewed commit, and CI is green. These three PRs wait on this answer alone. #22 merges first, then #28 and #30. If `master` moves on, each needs one more master merge, of `memory/status.md` only, right before its merge.
- **Why it blocks:** AGENTS.md says these PRs are not ready until Grok Bot's findings are answered. The findings are private, so the orchestrator cannot check them.
- **Open point:** it is not clear whether Colmena Security reviews open PR branches, or only `master`.
- **Proposal:** after its run, Colmena Security, or David, posts a PR comment such as "Security review done at `<sha>`, no open findings". This holds no finding content. The orchestrator then merges pinned to that same SHA. It needs a change to `agents/grok-bot.md`, which David has to approve.

### Q-05: Grok Bot's daytime runs (open, 2026-12-22)

- **Refers to:** #16.
- **What `agents/grok-bot.md` says:** it describes a night shift only.
- **What happened:** on 2026-12-22 at 12:37 UTC, Grok Bot (signed "Cursor Agent") pushed to #16 in reaction to a PR comment.
- **Question:** please confirm that Grok Bot also runs during the day, on PR comments, and from which tool. Then `agents/grok-bot.md` can be updated, and the orchestrator can plan around it.

### Q-02: how many tasks Colmena Coder does per night (open, 2026-12-22)

- **Refers to:** #38, #39 and #40, spec 011.
- **What `agents/grok-bot.md` says:** Coder does one task per run.
- **What happened:** on the night of 2026-12-21 it did all three spec 011 tasks (#41, #42 and #43). Either its instructions allow more than one, or the rule changed.
- **Question:** please confirm the real limit, so that `agents/grok-bot.md` matches it and the orchestrator can plan the right amount of overnight work.

## Answered and decided

### D-10: workers no longer edit `memory/status.md` (decided, 2026-12-22, was Q-03)

- **Refers to:** #58 and #56, which conflicted with `master` only on this file, so GitHub did not even run CI on them. Before that, #16, #20, #41, #42 and #43.
- **Decision:** each worker PR ends its description with a "Status line". The orchestrator copies it into `memory/status.md` when it merges. AGENTS.md point 4 of the definition of done, `docs/how-we-work.md` and the task notes of specs 009, 011 and 012 now say so.
- **Why now:** with Cursor, Grok Build and Grok Bot all opening PRs on the same day, every merge broke every other open PR. You gave the orchestrator freedom to decide; this is easy to revert if you prefer the old rule.
- **Grok Bot:** it reads AGENTS.md before every task, so it follows the new rule. If its own instructions in Grok Bot mention `memory/status.md`, please update them.

### D-09: spec 012, the 3D world (decided, 2026-12-22)

- **Refers to:** spec 012, the PR that adds it.
- **Decisions:**
  - a separate package, `@colmena/world` (`ui/world/`), with no dependency on the office, so Grok Bot can build both in parallel, and the app loads three.js only when the world is first shown;
  - v1 has one floor, the open repository. Each task is a room, agents with no task stand in the lobby, and a subagent goes to its parent's room;
  - fixed isometric camera, no orbit controls. The agent list next to the world is always visible, so the app works without WebGL and the e2e test does not need it;
  - the "how many agents" question from the vision becomes a manual check: 30 sample agents at 30 fps or more on your laptop (C-114).
- **How it was decided:** one round with the debater, which agreed once its points were taken in.
- **For you:** nothing to approve. When the world lands, C-114 needs you to open the app with `?sample=30&debug` for a minute.

### D-08: spec 009, and the terminal moves to a new feature 014 (decided, please confirm, 2026-12-22)

- **Refers to:** spec 009 (2D office), the PR that adds it.
- **Decisions:**
  - the office components go in a new package, `@colmena/office` (`ui/office/`), and are presentational: they use their own view-model types with the same field names as the contracts, so Grok Bot can build them before #22 merges. Only the wiring task (Cursor) imports the contracts, with a compile-time check that the types still match;
  - T1 to T4 go to Grok Bot. Only T1 gets the `grokbot` label at first, because Colmena Coder takes the oldest open issue and an issue stays open until its PR merges. T2 to T4 get the label after T1 merges;
  - the in-app terminal, the agent chat and the diff move out of 009 into a new feature 014. The PRD gets a 014 row, US-04 now maps to 006, 009 and 014, and the v1 gate says that 014 is part of it. Feature 007's text now points at 014.
- **How it was decided:** one round with the debater, which agreed once its points were taken in.
- **For you:** the PRD change needs your approval. If you disagree, say so and the orchestrator reverts it.

### D-07: `grokbuild` issue label (decided, 2026-12-22)

- **Refers to:** #46.
- **Decision:** AGENTS.md gives Grok Build the ACP adapter, but there was no issue label for it. The orchestrator added `grokbuild` to the label list in AGENTS.md and created it on GitHub. The 005 T2 and 006 T1 to T3 issues will use it.

### D-06: spec 006 design choices (decided, 2026-12-22)

- **Refers to:** #46, spec 006 (ACP adapters).
- **Decisions:**
  - the ACP client runs inside the app, as a library, not as a separate process over the named pipe;
  - Colmena never auto-allows a permission request;
  - the folder is a free text field, checked by the command, with no native dialog. The trust model explains why;
  - Grok Build does T1 to T3, and the Claude review of the privacy and limits code is mandatory.
- **How it was decided:** two rounds with the debater, which reached agreement, and three reviewer rounds, the last one ok.
- **For you:** nothing to approve. The issues are created once #22 is merged.

### D-05: no pnpm overrides for the remaining Dependabot alerts (decided, 2026-12-22)

- **Refers to:** #16.
- **Context:** #16 upgrades WebdriverIO to 10.2.0, which takes the alerts from 16 to 7. The 7 left are moderate, in dev-only e2e tooling, and need major-version jumps of transitive packages (`css-what`, `glob`, `minimatch`). Forcing those could break the e2e runner.
- **Decision:** merge #16, write a short risk-acceptance note for the rest, and revisit the alerts when upstream ships fixes.
- **Risk note (after #16 merged, 2026-12-22):**
  - **Open alerts:** Dependabot shows 7, all transitive and all in `pnpm-lock.yaml`:
    - `parse5` 7.3.0 (#18), **high**, fixed in 8.1.1;
    - `glob` (#17), medium;
    - `css-what` 6.2.2 (#14 to #16), medium, fixed in 8.1.0;
    - `minimatch` (#8, #12), medium.
  - **Where `parse5` comes from:** `jsdom` 26.1.0, which the desktop component tests use, and `cheerio` through `webdriverio` 10.2.0 in `tests/e2e`.
  - **Why the risk is accepted for now:**
    - every alert is in dev tooling only, and nothing ships in the app;
    - the tools parse only our own test pages and code, on the developer's machine and in CI.
  - **Follow-up:** issue #50 asks Grok Bot to clear `parse5` through normal upgrades (`jsdom`, or a WebdriverIO patch release), with no overrides. The rest is revisited at the next WebdriverIO release.

### D-04: who resolves conflicts on Grok Bot's PRs (decided, revised 2026-12-22)

- **Refers to:** #16, #41, #42 and #43.
- **First decision:** the orchestrator assumed Grok Bot only runs at night, so it merged `master` into #16 itself, with only the merge commit and the status line. This follows the precedent of #20, from Antigravity.
- **What happened next:** one minute later, Grok Bot pushed its own merge of `master` to #16. Its commits are signed "Cursor Agent". This suggests that Grok Bot also works during the day and reacts to PR comments. Q-05 asks David to confirm.
- **Revised decision:** the orchestrator no longer pushes to Grok Bot's branches. It asks for the change in a PR comment, so two agents are never on one branch, as AGENTS.md requires. CI and the reviewer then run on the new head before a pinned merge.

### D-03: the `debater` subagent (decided, 2026-12-22)

- **Refers to:** #44.
- **Decision:** David asked for a debater. It critiques the orchestrator's plans and steps, and never writes code. Its tools are read-only (`Read`, `Grep` and `Glob`), as set in `.claude/agents/debater.md`. `CLAUDE.md` caps each debate at three rounds.

### D-02: Dependabot security updates disabled, alerts kept (answered, 2026-12-21)

- David turned off "Dependabot security updates" (Settings → Advanced Security), and the alerts stay on. The failing automatic update runs stop; the alerts are still visible in the Security tab.

### D-01: Node updated (answered, 2026-12-21)

- David updated Node to v24.22.3. That meets the >= 24.22.1 that #16 needs.
