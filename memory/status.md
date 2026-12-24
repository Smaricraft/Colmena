# Project status

One line per event, newest first. Only the orchestrator writes it: each worker PR ends with a "Status line" in its description, and the orchestrator copies it here when it merges (decision D-10 in `memory/for-david.md`).

| Date and time | Who | What |
| --- | --- | --- |
| 2026-12-24 | claude (orchestrator) | MVP day (David away): spec 016 (#100, MVP workspace, C-174 to C-179), core PTY #103 (014-T1) and app workspace #104 written by Claude developers and reviewed, with a security pass by the reviewer instead of Grok Bot on David's instruction. Demo branch `claude/mvp-demo` joins #96 and #104 for trying the app without merging. Nothing merged by request; merge order in `memory/for-david.md`. |
| 2026-12-22 | claude (orchestrator) | Spec 015: temporary preview with sample data (C-170 to C-173). |
| 2026-12-22 | grokbuild | Branch `grokbuild/fix-parse5-dev` (#91): jsdom upgraded to 31.3.0 so desktop, office and world tests use parse5 8.1.1; WebdriverIO stays at 10.2.0. |
| 2026-12-22 | cursor | Branch `cursor/office-terminal-chat-diff` (#90): `TerminalView`, `ChatPanel`, `DiffView` and the AgentPanel `chat` and `diff` slots in `@colmena/office` (C-143 to C-146). |
| 2026-12-22 | cursor | Branch `cursor/world-building` (#77, PR #86): world view, canvas and building in `@colmena/world` (C-106, C-107), with the spec 012 room `kind` and empty lobby id. |
| 2026-12-22 | claude (orchestrator) | Merged spec 008 (#88), #83, #85, #89. Spec 012: rooms gain `kind` (lobby or task), because a task named `lobby` shared the lobby's id. Grok Bot queue for tonight: #47; issues #48 and #50 moved to Grok Build. |
| 2026-12-22 | grokbuild | Branch `grokbuild/spec-ts-strings` (#48): TypeScript `'` and `"` strings end at a newline in the spec test scanner (C-58). |
| 2026-12-22 | grokbuild | Branch `grokbuild/office-alerts-ui` (#80): `OrderTree`, `AlertsPanel` and `AlertBadge` in `@colmena/office` (C-122 to C-124). |
| 2026-12-22 | cursor | Branch `cursor/world-card` (#79): `AgentList` and `WorldCard` in `@colmena/world` (C-110, C-111). |
| 2026-12-22 | claude (orchestrator) | Spec 008 (MCP switchboard; C-154 to C-169) and decision 0006: per-launch tokens, one level of delegation with caps and a pause toggle, cursor-based inbox, framing of relayed text; contracts, core and `colmena-mcp` (Claude), launcher and ACP `mcpServers` (Grok Build), app (Cursor), e2e (OpenCode). Spec 012 C-107 room names amended. Merged spec 014 (#81), #73, #75, #82, #87. Issues #84 (014-T4) and #48, #74, #77 to #80 reassigned to idle day agents. |
| 2026-12-22 | grokbuild | Branch `grokbuild/first-run-ui` (#74): `FirstRunWizard` and `DisconnectDialog` in `@colmena/office` (C-127, C-128). |
| 2026-12-22 | grokbuild | Branch `grokbuild/world-characters` (#78): world characters and envelopes in `@colmena/world` (C-108, C-109). |
| 2026-12-22 | cursor | Branch `cursor/spec-panel` (#65): `SpecPanel` in `@colmena/office` (C-116). |
| 2026-12-22 | grokbuild | Branch `grokbuild/office-agent-panel` (#63): `AgentPanel` in `@colmena/office` (C-99, C-100). |
| 2026-12-22 | claude (orchestrator) | Spec 014 (in-app terminal, chat and diff; C-135 to C-153) and decision 0005 (ConPTY via `portable-pty` plus a Job Object): PTY manager and diff in the core (Claude), Claude Code command (Grok Build), terminal, chat and diff components (Grok Bot), wiring split T5a/T5b (Cursor), e2e (OpenCode); C-153 replaces C-90. Merged #69, #72, #76. Issues #77 to #79 (012-T2 to T4) and #80 (010-T2) for Grok Bot. |
| 2026-12-22 | grokbuild | Branch `grokbuild/office-alerts-model` (#70): order tree and alerts as pure functions in `@colmena/office` (C-119 to C-122). |
| 2026-12-22 | cursor | Branch `cursor/world-model` (#57): `@colmena/world` layout, flights, sample data and placeholders (C-103 to C-105). |
| 2026-12-22 | cursor | Branch `cursor/office-timeline` (#62): `Timeline` and `TimelinePanel` in `@colmena/office` (C-97, C-98). |
| 2026-12-22 | claude (orchestrator) | Spec 013 (first-run assistant and reversible project connection; C-127 to C-134): wizard and disconnect dialog in `@colmena/office` (Grok Bot), `TaskRegistry::forget` in the core (Claude), settings, commands and folder picker (Cursor), e2e (OpenCode), manual no-trace check. Merged spec 010 (#67); issue #70 (010-T1, Grok Bot); #57 moved to Cursor. |
| 2026-12-22 | claude (orchestrator) | Spec 010 (communications and alerts; C-119 to C-126): order tree and three alerts (unanswered order, loop, delivery without proof) as pure functions and components in `@colmena/office` (Grok Bot), wiring (Cursor), e2e (OpenCode); "out of its lane" deferred. Merged #59 (spec 011 panel) and #64. Issues #65 (011-T6, Grok Bot), #66 (005-T2a, Grok Build, stacked on #22); #62 moved to Cursor. |
| 2026-12-22 | cursor | Branch `cursor/office-roster` (#61): `OfficeShell` and `AgentRoster` in `@colmena/office` (C-95, C-96). |
| 2026-12-22 | claude (orchestrator) | Spec 011 T5 to T8 (spec panel; C-115 to C-118): shared `build_report` in `spec/` (Grok Bot), `SpecPanel` in `@colmena/office` (Grok Bot), `spec_report` command reading `.colmena/results/` (Cursor), e2e (OpenCode). `/.colmena/` added to `.gitignore`. Merged spec 012 (#55); issue #57 (012-T1) for Grok Bot; #54 moved to Cursor (PR #58, merged). Merged #60 (D-10: workers put their status line in the PR description). Issues #61 (009-T2, Cursor), #62 and #63 (009-T3, T4, Grok Bot). |
| 2026-12-22 | cursor | Branch `cursor/office-model` (#54): `@colmena/office` package with view model, `buildRoster` and `layoutTimeline` (C-91 to C-94). |
| 2026-12-22 | claude (orchestrator) | Spec 012 (simple 3D world; C-103 to C-114): `@colmena/world` presentational package (Grok Bot T1 to T4), world/office switch in the app (Cursor), e2e (OpenCode), manual 30-agent smoothness check. Merged spec 009 (#53); issue #54 (009-T1) for Grok Bot; 006-T1 (#52) dispatched to Grok Build, stacked on #22. |
| 2026-12-22 | claude (orchestrator) | Spec 009 (2D office; C-91 to C-102): `@colmena/office` presentational package (Grok Bot T1 to T4), wiring in the app (Cursor), e2e (OpenCode). Terminal, chat and diff move to a new feature 014. |
| 2026-12-22 | claude (orchestrator) | Spec 007 (create a task: worktree plus agent; C-79 to C-90): task registry in the core, Claude Code launcher with `--settings` and `COLMENA_TASK`, tasks panel. Amends 005 C-46 and 006 C-71/C-73 to carry the task id. |
| 2026-12-22 | claude (orchestrator) | Merged #16, #41, #42, #43, #45 and #46 (spec 006). Overnight issues for Grok Bot: #47 (011-T4 `colmena-spec check`) #48 (TypeScript strings in the test scanner) and #50 (high `parse5` advisory in dev dependencies). New `grokbuild` label. |
| 2026-12-22 | claude (orchestrator) | Spec 006 (ACP adapters for Grok Build and OpenCode; C-67 to C-78): in-app ACP client, privacy rules, fixed launch profiles, fake agent for tests. |
| 2026-12-21 | grokbot | Branch `grokbot/fix-e2e-dev-dependencies`: upgraded `@colmena/e2e` WebdriverIO packages from 9.x to 10.2.0; `pnpm audit --audit-level=moderate` went from 16 advisories (5 high, 10 moderate, 1 low) to 7 moderate. Remaining `css-what`, `glob` and `minimatch` advisories need root `pnpm.overrides`. Windows CI `c10_smoke` passed on this branch. |
| 2026-12-22 | claude (orchestrator) | New `debater` subagent (`.claude/agents/debater.md`): critiques the orchestrator's plans and steps until they agree; never writes code. |
| 2026-12-22 | grokbot | Branch `grokbot/feat-spec-links` (#39): test scanner and linker in `spec/` for Rust and TypeScript tests (C-57 to C-60). |
| 2026-12-22 | grokbot | Branch `grokbot/feat-spec-results` (#40): JUnit and libtest results, merging and the traffic light in `spec/` (C-61 to C-64). |
| 2026-12-22 | grokbot | Branch `grokbot/feat-spec-reader` (#38): Spec Kit reader in `spec/` for features, criteria and task rows (C-53 to C-56). |
| 2026-12-21 | claude (orchestrator) | Spec 011 (spec reader, test links, traffic light; C-53 to C-66) and the `spec/` crate skeleton, so Grok Bot can build T1 to T3 overnight in parallel. |
| 2026-12-21 | opencode | Branch `opencode/dev-guide-elevated` (#35): troubleshooting entry in `docs/development.md` for elevated shells and the e2e test (`DevToolsActivePort file doesn't exist`), with the WebView2 HKLM policy `reg add` and `reg delete` commands. |
| 2026-12-21 | claude (orchestrator) | `docs/how-we-work.md`: plain-language explanation of the AI team workflow, linked from README. |
| 2026-12-21 | claude (worker) | Branch `claude/ci-hardening` (#31): actions pinned to SHAs, 7-day e2e log retention, PR-only cancel-in-progress, release C-27 perf step. |
| 2026-12-21 | claude (orchestrator) | README links the development guide; Antigravity nearly out of tokens, docs go to OpenCode. |
| 2026-12-21 | antigravity | Branch `antigravity/dev-guide` (#8): Windows development guide in `docs/development.md` (C-13); checked prerequisites, `pnpm install --frozen-lockfile`, frontend build, `cargo fmt`, `cargo clippy`, `cargo test --workspace`, `pnpm lint`, and `pnpm test`. |
| 2026-12-21 | claude (worker) | Branch `claude/ci-windows` (#7, PR #14): Windows CI workflow (C-11), the AGENTS.md "Commands" section (C-12) and stale root `Cargo.toml` comment removed. e2e fixed on `windows-latest`: the runner is elevated, so WebView2 158 ignored msedgedriver's `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`; CI now sets the HKLM `AdditionalBrowserArguments` policy. Full CI green. |
| 2026-12-21 | claude (orchestrator) | Decision 0004 (bus frames and IPC handshake contracts). |
| 2026-12-21 | claude (orchestrator) | Spec 005 (Claude Code hooks and the local IPC channel, C-41 to C-52). |
| 2026-12-21 | claude (orchestrator) | Spec 004 (worktree management in the core, C-33 to C-40). |
| 2026-12-21 | claude (worker) | Branch `claude/contracts-v1` (#19): `Event` and `Message` v1 with `parse_event`/`parse_message`, generated TS and JSON Schema, fixtures, safe generator paths. C-14 to C-22 green locally; waiting for the reviewer and Grok Bot. |
| 2026-12-21 | claude (orchestrator) | Spec 003 (event bus, UI channel, demo mode, C-23 to C-32). |
| 2026-12-21 | claude (orchestrator) | Spec 002 (contracts v1, C-14 to C-22) and decision 0003 (event and message format v1). |
| 2026-12-21 | claude (orchestrator) | `agents/team.yaml`: OpenCode cannot push; the orchestrator pushes its branches. |
| 2026-12-21 | claude (orchestrator) | End of day. Merged #9, #10, #11, #12 and #13 (issues #4, #5 and #6 closed). Open: PR #14 (#7, Windows CI, Claude) waiting for its first CI run and review. Next: review and merge #14, then T5 (#8, development guide; Antigravity, else the `docs` chain). Notes: OpenCode cannot `git push` (the orchestrator pushes its branches); the orchestrator may now merge after the reviewer's ok. |
| 2026-12-21 | opencode | Branch `opencode/e2e-smoke` (#6): `@colmena/e2e` WebdriverIO + `tauri-driver` + msedgedriver smoke test (`c10_smoke`, C-10) green locally; root `pnpm-workspace.yaml` `allowBuilds` exception granted by the orchestrator. |
| 2026-12-20 | cursor | Branch `cursor/tauri-desktop-app` (#5): `@colmena/desktop` Tauri 2 shell with `app_info`, minimal capabilities, C-06 to C-09 green locally. |
| 2026-12-18 | claude (developer) | Branch `claude/workspace-skeleton` (#4): Cargo and pnpm workspaces, pinned toolchain, `colmena-contracts` with `AppInfo` and generated TS, `colmena-core::app_info()`. C-01 to C-05 green locally. `apps/*/src-tauri` member waits for T2 (Cargo rejects an empty glob). |
| 2026-12-18 | claude (worker) | CLAUDE.md: orchestrator plans and delegates; one AI and branch per task. |
| 2026-12-18 | claude (orchestrator) | v1 started: PRD, user profiles and stories, and spec 001 (Tauri skeleton, C-01 to C-13, tasks T1 to T5) on `claude/v1-prd-and-skeleton-spec`. |
| 2026-12-18 | claude (orchestrator) | Branch `claude/initial-structure`: subagents in `.claude/agents/`, module table and root/lockfile, tests, issues and security review rules in `AGENTS.md`, decisions 0001 and 0002. |
| 2026-12-18 | david | Repository docs and agent configuration translated to English; agents still reply to David in Spanish. |
| 2026-12-18 | claude (orchestrator) | Moved subagents from `agentes/claude/` to `.claude/agents/`. Sent David a proposed structure and improvements; no code yet. |
