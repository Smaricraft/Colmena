# For David: decisions and open questions

This is the orchestrator's decision log for David. It holds only non-sensitive questions and decisions: never the contents of a security finding. Newest first. Each item has a status (**open** or **answered**), a date and the PR or issue it refers to.

## Open

### Q-04: Colmena Security's review of the core and contracts PRs (open, 2026-12-22)

- **Refers to:** #22 (contracts v1), #28 (event bus), #30 (worktree manager).
- **Question:** please confirm Colmena Security's review state for each PR at the head commit that will be merged. The heads are listed in each PR's latest orchestrator comment, after today's merge of master.
- **Why it blocks:** AGENTS.md says these PRs are not ready until Grok Bot's findings are answered. The findings are private, so the orchestrator cannot check them.
- **Open point:** it is not clear whether Colmena Security reviews open PR branches, or only `master`.
- **Proposal:** after its run, Colmena Security, or David, posts a PR comment such as "Security review done at `<sha>`, no open findings". This holds no finding content. The orchestrator then merges pinned to that same SHA. It needs a change to `agents/grok-bot.md`, which David has to approve.

### Q-03: stop worker PRs from editing `memory/status.md` (open, 2026-12-22)

- **Refers to:** #16, #41, #42, #43, and most earlier PRs.
- **Problem:** every PR adds a line at the top of `memory/status.md`. Once one merges, the others conflict on that line. Grok Bot can only fix its PRs at night, so its PRs wait a day for a one-line conflict.
- **Proposal:** workers put their status line in the PR description, and the orchestrator adds it to `memory/status.md` when it merges.
- **Needs approval:** this changes point 4 of the Definition of done in AGENTS.md, so David has to approve it.

### Q-02: how many tasks Colmena Coder does per night (open, 2026-12-21)

- **Refers to:** #38, #39 and #40, spec 011.
- **What `agents/grok-bot.md` says:** Coder does one task per run.
- **What happened:** on the night of 2026-12-21 it did all three spec 011 tasks (#41, #42 and #43). Either its instructions allow more than one, or the rule changed.
- **Question:** please confirm the real limit, so that `agents/grok-bot.md` matches it and the orchestrator can plan the right amount of overnight work.

## Answered and decided

### D-05: no pnpm overrides for the remaining Dependabot alerts (decided, 2026-12-22)

- **Refers to:** #16.
- **Context:** #16 upgrades WebdriverIO to 10.2.0, which takes the alerts from 16 to 7. The 7 left are moderate, in dev-only e2e tooling, and need major-version jumps of transitive packages (`css-what`, `glob`, `minimatch`). Forcing those could break the e2e runner.
- **Decision:** merge #16, write a short risk-acceptance note for the rest, and revisit the alerts when upstream ships fixes. This was agreed with the debater.

### D-04: the orchestrator resolves one-line `status.md` conflicts on Grok Bot's PRs (decided, 2026-12-22)

- **Refers to:** #16, #41, #42 and #43. The same was done for #20 (Antigravity).
- **Decision:** Grok Bot only runs at night, so nobody else is on its branches during the day. The orchestrator merges `master` into them, with only the merge commit and the status line. It re-runs CI and the reviewer on the new head, then merges pinned to that head.
- **Why:** AGENTS.md forbids two AIs on one branch at the same time, which is not the case here, and the alternative costs a day per conflict.
- Comment on each PR explains this.

### D-03: the `debater` subagent (decided, 2026-12-22)

- **Refers to:** #44.
- **Decision:** David asked for a debater. It critiques the orchestrator's plans and steps, for at most three rounds, and never writes code. It only reads files.

### D-02: Dependabot security updates disabled, alerts kept (answered, 2026-12-21)

- David turned off "Dependabot security updates" (Settings → Advanced Security), and the alerts stay on. The failing automatic update runs stop; the alerts are still visible in the Security tab.

### D-01: Node updated (answered, 2026-12-21)

- David updated Node to v24.22.3. That meets the >= 24.22.1 that #16 needs.
